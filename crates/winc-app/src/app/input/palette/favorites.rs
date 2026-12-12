//! 命令面板中的文件收藏，读取用户配置目录下的 `favorites.json`。

use super::*;

const FAVORITES_FILE: &str = "favorites.json";
const OPEN_FILE_COMMAND: &str = "open_file";

/// 读取命令配置中的文件收藏；无效项及其他命令忽略，路径必须是绝对路径。
fn parse_favorites(text: &str) -> Vec<(String, PathBuf)> {
    use winc_config::Json;
    let Some((Json::Array(items), _)) = Json::parse_jsonc(text) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            if item.get("command")?.as_str()? != OPEN_FILE_COMMAND {
                return None;
            }
            let caption = item.get("caption")?.as_str()?;
            let path = PathBuf::from(item.get("args")?.get("file")?.as_str()?);
            (!caption.trim().is_empty() && path.is_absolute()).then(|| (caption.to_owned(), path))
        })
        .collect()
}

impl App {
    /// 每次打开面板时重读收藏，之后输入查询只筛选内存中的列表。
    #[allow(clippy::disallowed_methods, reason = "只读取本机用户配置目录中的收藏")]
    pub(in crate::app) fn load_palette_favorites(&mut self) {
        self.overlays.picker.favorites = self
            .store
            .config_path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path.with_file_name(FAVORITES_FILE)).ok())
            .map(|text| parse_favorites(&text))
            .unwrap_or_default();
    }

    /// 收藏编号接在全部内置和插件条目之后，隐藏或被筛掉的条目仍占用原编号。
    fn favorites_base(&self) -> usize {
        palette().len()
            + self.plugin_commands().len()
            + self.plugin_dialogs().len()
            + self.plugin_input_groups().len()
            + self.settings.listed.plugins
    }

    pub(super) fn append_palette_favorites(&self, query: &str, hits: &mut Vec<usize>) {
        let favorites = &self.overlays.picker.favorites;
        if favorites.is_empty() {
            return;
        }
        let query = needle(query);
        let base = self.favorites_base();
        let mut matches: Vec<_> = favorites
            .iter()
            .enumerate()
            .filter_map(|(i, (caption, _))| Some((palette_score(&query, &[caption])?, base + i)))
            .collect();
        matches.sort_unstable();
        hits.extend(matches.into_iter().map(|(_, index)| index));
    }

    pub(crate) fn palette_favorite(&self, index: usize) -> Option<(&str, &str)> {
        let offset = index.checked_sub(self.favorites_base())?;
        let (caption, path) = self.overlays.picker.favorites.get(offset)?;
        Some((caption, path.to_str()?))
    }

    pub(super) fn open_palette_favorite(&mut self, index: usize) -> bool {
        let Some((_, path)) = self.palette_favorite(index) else {
            return false;
        };
        let path = PathBuf::from(path);
        self.close_picker();
        self.open_path(&path);
        true
    }
}

#[test]
fn favorites_accept_file_commands_and_ignore_invalid_entries() {
    let path = std::env::temp_dir().join("常用 文件.txt");
    let encoded = winc_config::Json::String(path.to_string_lossy().into_owned()).compact();
    let text = format!(
        r#"[
            // 兼容手写配置中的注释和末尾逗号。
            {{"caption":"fav: 常用文件","command":"open_file","args":{{"file":{encoded}}}}},
            {{"caption":"其他命令","command":"exec","args":{{"file":{encoded}}}}},
            {{"caption":" ","command":"open_file","args":{{"file":{encoded}}}}},
            {{"caption":"相对路径","command":"open_file","args":{{"file":"relative.txt"}}}},
            {{"caption":"缺少参数","command":"open_file"}},
            null,
        ]"#
    );
    assert_eq!(parse_favorites(&text), vec![("fav: 常用文件".into(), path)]);
    assert!(parse_favorites("invalid json").is_empty());
    assert!(parse_favorites("{}").is_empty());
}
