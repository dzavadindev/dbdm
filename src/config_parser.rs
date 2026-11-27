use regex::Regex;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

static PARAMS_REGEXP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<from>/?\S+/?)[ \t]+(?P<to>/?\S+/?)[ \t]*$")
        .map_err(|err| format!("Regex init error: {}", err))
        .unwrap()
});
static HOME_DIR: LazyLock<String> = LazyLock::new(|| env::var("HOME").expect("Can't read $HOME"));
static XDG_CONFIG_HOME: LazyLock<String> = LazyLock::new(|| {
    env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", HOME_DIR.as_str()))
});

#[derive(Debug, PartialEq)]
pub struct Link {
    pub from: PathBuf,
    pub to: PathBuf,
}

#[derive(Debug)]
pub struct Config {
    pub links: Vec<Link>,
    pub copies: Vec<Link>,
}

pub fn read_config(path: &PathBuf) -> Result<Config, String> {
    let content = fs::read_to_string(path)
        .map_err(|err| format!("Cannot read config file {}: {}", path.display(), err))?;

    let mut links: Vec<Link> = Vec::new();
    let mut copies = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        if line.is_empty() {
            continue;
        };

        let link =
            parse_line(line).map_err(|err| format!("Line {}: {}\n  {}", idx + 1, err, line))?;
        if line.split_once('=').unwrap().0.trim() == "copy" {
            copies.push(link);
        } else {
            links.push(link);
        }
    }

    Ok(Config { links, copies })
}

fn parse_line(line: &str) -> Result<Link, String> {
    // Read split out the line
    let (text_kind, mut text_params) = match line.split_once('=') {
        Some((a, b)) => (a, b),
        None => {
            return Err("Missing '='. Use 'link = <from> <to>' or 'copy = <from> <to>'.".into());
        }
    };
    text_params = text_params.trim();

    if !matches!(text_kind.trim(), "link" | "copy") {
        return Err(format!(
            "Unknown entry '{}'. Use 'link' or 'copy'.",
            text_kind.trim()
        ));
    }

    let arg_count = text_params.split_whitespace().count();
    if arg_count != 2 {
        return Err(format!(
            "Expected two paths (<from> <to>), found {}.",
            arg_count
        ));
    }

    if let Some(caps) = PARAMS_REGEXP.captures(text_params) {
        let from = caps.name("from").unwrap().as_str();
        let to = caps.name("to").unwrap().as_str();

        let from = expand_keywords(from)?;
        let to = expand_keywords(to)?;

        let from_path = PathBuf::from(&from);
        let to_path = PathBuf::from(&to);

        let from_meta = std::fs::metadata(&from_path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                format!("Source does not exist: {}", from_path.display())
            } else {
                format!("Cannot read source {}: {}", from_path.display(), err)
            }
        })?;
        if text_kind.trim() == "copy" && !from_meta.is_file() {
            return Err(format!(
                "Copy source must be a file: {}",
                from_path.display()
            ));
        }
        let to_meta = std::fs::symlink_metadata(&to_path).ok();
        let to_ends_with_slash = to.ends_with('/');

        if from_meta.is_dir() {
            if let Some(ref meta) = to_meta {
                if meta.is_file() {
                    return Err(format!(
                        "Destination {} is a file, but the source is a directory.",
                        to_path.display()
                    ));
                }
            }
        }

        if from_meta.is_file() {
            if to_meta.is_none() && to_ends_with_slash {
                return Err(format!(
                    "Destination directory does not exist: {}",
                    to_path.display()
                ));
            }
        }

        if !to_path.exists() {
            if let Some(parent) = to_path.parent() {
                if !parent.exists() {
                    return Err(format!(
                        "Parent directory does not exist: {}",
                        parent.display()
                    ));
                }
            } else {
                return Err(format!(
                    "Destination has no parent directory: {}",
                    to_path.display()
                ));
            }
        }

        return Ok(Link {
            from: PathBuf::from(&from),
            to: PathBuf::from(&to),
        });
    }

    Err("Expected two paths separated by a space or tab.".into())
}

fn expand_keywords(line: &str) -> Result<String, String> {
    if line.contains('!')
        && !line.contains("!here")
        && !line.contains("!home")
        && !line.contains("!xdg_conf")
    {
        return Err(format!(
            "Unknown keyword in '{}'. Use !here, !home, or !xdg_conf.",
            line
        ));
    }

    let mut expanded = line.to_string();
    if expanded.contains("!here") {
        let here =
            std::env::current_dir().map_err(|err| format!("Failed to resolve !here: {}", err))?;
        expanded = expanded.replace("!here", &here.to_string_lossy());
    }

    expanded = expanded.replace("!home", HOME_DIR.as_str());
    expanded = expanded.replace("!xdg_conf", XDG_CONFIG_HOME.as_str());
    Ok(expanded)
}
