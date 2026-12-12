use super::*;

#[test]
fn command_palette_opens_favorites_and_reloads_the_configuration() {
    use crate::app::plugins::PluginCatalog;

    let dir = navigation_folder("palette-favorites");
    let file = dir.join("main.py");
    let config = dir.join("favorites.json");
    let encoded = winc_config::Json::String(file.to_string_lossy().into_owned()).compact();
    let text = format!(
        r#"[{{"caption":"fav: 常用文件","command":"open_file","args":{{"file":{encoded}}}}}]"#
    );
    std::fs::write(&config, &text).unwrap();
    let mut app = blank_app(false);
    app.store.config_path = Some(dir.join("config.json"));

    // 同时存在插件与收藏时，筛选任意一类都不能把另一类的条目当成当前选项。
    let plugins = dir.join("plugins");
    std::fs::create_dir_all(plugins.join("tools")).unwrap();
    std::fs::write(
        plugins.join("tools/plugin.json"),
        r#"{"id":"tools","name":"Sample Tools","version":"1.0.0","winc":">=0.2.0"}"#,
    )
    .unwrap();
    app.config.plugins_enabled = Some(true);
    app.receive_plugins(Some(Arc::new(PluginCatalog::load(plugins, &[], || true))));
    app.open_palette();
    app.overlays.picker.input.set_text(">Sample Tools");
    app.picker_refresh();
    assert_eq!(app.overlays.picker.hits.len(), 1);
    app.picker_accept();
    assert_eq!(app.settings.listed.plugin_page, Some(0));
    app.close_settings();

    // 无需打开项目；收藏可以通过命令面板搜索并打开。
    app.open_palette();
    app.overlays.picker.input.set_text(">fav:");
    app.picker_refresh();
    assert_eq!(app.overlays.picker.hits.len(), 1);
    paint(&mut app);
    app.picker_accept();
    assert!(!app.overlays.picker.open);
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&file));
    assert!(app.history.commands.is_empty());

    // 已经打开的文件再次选择只切换标签，不重复创建。
    let tabs = app.editor.tab_count();
    app.open_palette();
    app.overlays.picker.input.set_text(">fav: 常用");
    app.picker_refresh();
    app.picker_accept();
    assert_eq!(app.editor.tab_count(), tabs);

    // 保存配置后重新打开面板即可更新；快速打开输入 > 也能访问收藏。
    std::fs::write(&config, text.replace("常用文件", "新的名称")).unwrap();
    app.open_picker();
    app.overlays.picker.input.set_text(">fav: 新的");
    app.picker_refresh();
    assert_eq!(app.overlays.picker.hits.len(), 1);
    app.picker_accept();
    assert_eq!(app.editor.active().unwrap().path.as_ref(), Some(&file));

    // 配置损坏或移除后清空旧收藏，内置命令依然可用。
    for invalid in [Some("{"), None] {
        match invalid {
            Some(text) => std::fs::write(&config, text).unwrap(),
            None => std::fs::remove_file(&config).unwrap(),
        }
        app.open_palette();
        assert!(app.overlays.picker.favorites.is_empty());
        assert!(!app.overlays.picker.hits.is_empty());
        app.close_picker();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
