use crate::models::ConflictPolicy;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedOutput {
    Write(PathBuf),
    Skip(PathBuf),
}

fn normalize_for_compare(p: &Path) -> String {
    let canon = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_lowercase()
}

/// 严格保证：
/// 1. 自动创建输出目录；
/// 2. 绝对禁止覆盖原文件（即使输出目录与源文件同目录且扩展名相同，也强制追加后缀）；
/// 3. 目标重名时遵循策略（自动重命名或跳过），严禁静默覆盖。
pub fn resolve_output_path(
    input_path: &Path,
    output_dir: &Path,
    target_ext: &str,
    extra_suffix: Option<&str>,
    policy: ConflictPolicy,
) -> Result<ResolvedOutput, String> {
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("无法创建输出目录 {}: {}", output_dir.display(), e))?;

    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("output");

    let clean_ext = target_ext.trim_start_matches('.');
    let base_stem = match extra_suffix {
        Some(suf) if !suf.is_empty() => format!("{}{}", stem, suf),
        _ => stem.to_string(),
    };

    let input_norm = normalize_for_compare(input_path);
    let mut candidate = output_dir.join(format!("{}.{}", base_stem, clean_ext));

    // 防止同路径覆盖原文件
    if normalize_for_compare(&candidate) == input_norm {
        candidate = output_dir.join(format!("{}_converted.{}", base_stem, clean_ext));
    }

    if !candidate.exists() {
        return Ok(ResolvedOutput::Write(candidate));
    }

    match policy {
        ConflictPolicy::Skip => Ok(ResolvedOutput::Skip(candidate)),
        ConflictPolicy::AutoRename => {
            let rename_stem = candidate
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&base_stem)
                .to_string();
            for idx in 1..=9999u32 {
                let next = output_dir.join(format!("{} ({}).{}", rename_stem, idx, clean_ext));
                if !next.exists() && normalize_for_compare(&next) != input_norm {
                    return Ok(ResolvedOutput::Write(next));
                }
            }
            Err("重名文件数量过多，无法生成唯一输出文件名".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_naming_{}_{}", tag, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_never_overwrites_source_file() {
        let dir = temp_dir("same_dir");
        let src = dir.join("photo.png");
        fs::write(&src, b"orig").unwrap();

        let res = resolve_output_path(&src, &dir, "png", None, ConflictPolicy::AutoRename).unwrap();
        match res {
            ResolvedOutput::Write(p) => {
                assert_ne!(p, src);
                assert!(p.file_name().unwrap().to_string_lossy().contains("converted"));
            }
            _ => panic!("expected Write"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_auto_rename_and_skip() {
        let dir = temp_dir("conflict");
        let src = dir.join("clip.mov");
        let out_dir = dir.join("out");
        fs::create_dir_all(&out_dir).unwrap();
        fs::write(&src, b"src").unwrap();
        fs::write(out_dir.join("clip.mp4"), b"existing").unwrap();

        let r1 = resolve_output_path(&src, &out_dir, "mp4", None, ConflictPolicy::AutoRename).unwrap();
        assert_eq!(r1, ResolvedOutput::Write(out_dir.join("clip (1).mp4")));

        let r2 = resolve_output_path(&src, &out_dir, "mp4", None, ConflictPolicy::Skip).unwrap();
        assert_eq!(r2, ResolvedOutput::Skip(out_dir.join("clip.mp4")));

        let _ = fs::remove_dir_all(&dir);
    }
}
