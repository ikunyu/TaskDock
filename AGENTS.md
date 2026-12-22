# TaskDock 项目位置与接手约定

- 上一台电脑的开发目录是 E:\vibecoding\tododock。更换电脑后以 `git rev-parse --show-toplevel` 为准，支持任意可写目录。
- 工具调用显式使用实际仓库根目录。启动前检查 package.json、src-tauri/tauri.conf.json 及 Git 状态。
- 开始接手先读 HANDOFF.md 和 docs/path-migration-handoff.md，再核对 release-config.json 与Git状态。后续若再次迁移，以实际目录和用户最新说明为准，并更新路径交接。
- 用户可见的本地文件链接使用本机实际绝对路径；仓库内文档和脚本尽量使用相对路径，避免重新写死失效盘符。
- 历史阶段报告中的F盘路径仅作历史证据，不能用作当前执行目录或交付链接。不得通过重建F盘目录来掩盖路径错误。
- 接手时核对 release-config.json 与 src-tauri/src/db.rs；以实际源码为准，不修改已应用迁移、不删除真实用户数据。
- 开发目录与运行数据目录不同；数据由实际EXE路径决定，不能为了改文档路径而搬动或重建数据库。
