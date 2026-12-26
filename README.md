# 番茄钟

基于 [Optics](https://github.com/ming2k/optics) 的 Linux 桌面计时器。点击「开始」后自动在专注和休息之间切换。窗口被遮挡时仍会计时，退出应用后停止计时。

![番茄钟主界面、统计页和设置页](docs/preview.png)

## 节奏与提示

默认专注 25 分钟，短休 5 分钟，每完成 4 次专注长休 15 分钟。固定间隔能省去反复决定何时休息的步骤。[Biwer 等人的研究](https://doi.org/10.1111/bjep.12593)比较了 24/6、12/3 和自主休息，不能据此确定所有人的最佳时长。可以按任务和个人感受调整。

- 橙点表示当前专注，绿点表示本轮已完成的专注。跳过不计入完成次数。左侧重置键只重置计时和本轮进度，保留历史。
- 计时期间没有滴答声。休息结束时用上行双音提示回到任务，短休开始时用下行双音提示放下手头工作，长休开始时用低音长尾提示可以离开桌面。固定的声音对应关系便于不看屏幕也能判断阶段。
- 右上角扬声器控制自动提示。开启时立即试听当前阶段，关闭时停止播放。开启提示后，点击「开始」会响铃，暂停时响一声低沉的木质敲击音，继续时音调升高。两声各约 0.4 秒，静音时均不播放。设置页可单独试听，静音时仍可主动试听。
- 右上角调节键打开设置。分钟支持小数，时长舍入到秒。保存后保留正在运行或已暂停的倒计时。按 Esc 取消。设置保存在 `$XDG_CONFIG_HOME/pomodoro/settings`，默认位于 `~/.config/pomodoro/settings`。

## 专注记录

默认窗口为 360 × 510 逻辑像素，可以放大。点击首页底部的「累计专注」查看今日、近 7 天（含今天）和累计的专注次数与时长。打开统计页时计时继续运行。

每次自然结束的专注会保存完成时间和本次专注的秒数。暂停、休息和未完成的专注不计入时长。跨午夜的专注按本地完成日期归类。退出后保留历史，未完成的倒计时不会恢复。

按 [XDG 基础目录规范](https://specifications.freedesktop.org/basedir/latest/) 将个人历史存入 `$XDG_DATA_HOME/pomodoro/focus.sqlite3`，默认位置为 `~/.local/share/pomodoro/focus.sqlite3`。配置和历史分开保存。若 XDG 变量为空或使用相对路径，则使用默认位置。

## 构建与运行

需要 Linux Wayland、Vulkan 1.3、中文字体、ALSA 和 SQLite 3.38+ 开发库、Rust 1.85+ 工具链、pkg-config、libclang 以及 Optics 的原生构建依赖。项目使用同级目录 `../optics` 中的 Rust 绑定和 Meson 构建产物，已验证版本为 0.0.124。

若同级目录尚未准备好 Optics，在本项目根目录执行以下命令。

```sh
git clone https://github.com/ming2k/optics ../optics
git -C ../optics checkout --detach 9f05ee8e
meson setup ../optics/build ../optics
meson compile -C ../optics/build
```

已有 Optics 构建时直接运行 `cargo run`。运行 `cargo test` 可在无窗口环境检查计时、设置、音频波形和界面交互。使用 `cargo test audio_output -- --ignored` 会通过默认 ALSA 设备依次播放三个提示音。

### 中文字体与测试环境

应用通过 Optics 使用 Fontconfig 发现宿主字体。运行 `fc-list :lang=zh-cn` 可以检查当前环境能否找到中文字体。运行 `cargo test chinese_glyphs_render_distinctly -- --ignored` 可比较实际渲染的中文字形。

历史记录测试直接使用临时数据库。不要为了隔离数据库把整个进程的 `XDG_DATA_HOME` 指向空目录，这也会改变 Fontconfig 查找用户字体的位置。
