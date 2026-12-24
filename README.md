# 流萤 · 星穹档案

[打开角色展示厅](https://mzbgq29-ui.github.io/firefly-rs-open/) · [下载三端程序、Web 运行包与安卓 APK](https://github.com/mzbgq29-ui/firefly-rs-open/releases) · [版权与借物声明](NOTICE)

流萤站在星穹舞台上，随着呼吸轻轻起伏。拖动镜头看银发和裙褶随风摆动，靠近面部观察眼神和眨眼。页面使用 WebGL 2，桌面原生窗口使用 OpenGL 3.3 Core，安卓端使用纯 Rust 原生 OpenGL ES 3.0（ARM64 APK），多端共用同一套 Rust 角色驱动和 GLSL 着色器。

**非商业同人学习与实时渲染展示**。角色模型及贴图 © miHoYo / HoYoverse，模型编辑神帝宇。维护者已确认此项目的展示及分发授权，该授权不向访客转授。原始配布规则见[使用规则](assets/使用规则.txt)。

## 观赏设置

- **镜头**　全身、半身、面部、背面。暂停后可以继续调整镜头，重置返回全身正面。
- **神情**　温柔、笑眼、害羞、坚定、惊讶、放松。可立即眨眼、开关自动眨眼与视线跟随，循环试用「あ、い、う、え、お」口型。
- **舞台**　可选星穹展示厅、匹诺康尼黄金时刻、秘密基地萤火夜，切换静谧、柔风、夜风，单独开关萤火微粒。自动画质按设备能力选择，也可指定 Ultra、High、Medium、Low。

鼠标左键或单指拖动环绕，右键或双指拖动平移，滚轮或双指捏合缩放。轻点脸颊、头顶和衣摆会触发短暂的眨眼、微笑、脸红或微风。右下角可拍照、全屏、隐藏界面。拍照导出不含界面的 PNG。纯净模式下按 Z 或再次点击右下角的眼睛区域恢复界面。窄屏设备默认折叠面板。

| 按键 | 功能 |
| --- | --- |
| F1–F4 | 全身、半身、面部、背面 |
| R / Home | 重置镜头 |
| Space / P | 暂停或继续 |
| 1–6 | 按面板顺序切换六种神情 |
| B / A / L / M | 立即眨眼、自动眨眼、视线跟随、切换口型 |
| C / V / E | 切换舞台、风力、萤火 |
| F5–F8 | Ultra、High、Medium、Low |
| S | 网页下载 PNG，原生保存至 renders/ |
| Z | 网页纯净模式，原生切换窗口装饰 |
| T / 0 | 原生跟随头部、重置镜头 |

## 启动方式

网页可直接访问。预编译包只包含程序，运行时需在工作目录或解压后的网页目录内放置获授权的 `assets/`。原生端也可以设置 `FIREFLY_ASSETS` 指向该目录。Web 包请通过静态 HTTP 服务打开，服务器需为 WASM 提供 `application/wasm` 类型。

| 资源 | 文件 |
| --- | --- |
| 主模型 | 流萤3.0.pmx |
| 漫反射 | 脸.png、头发.png、衣服.png、表情.png |
| 材质 | mc1.png、mc3.png、toon2.png、toon3.png |

从源码构建需要 Rust、Cargo 和支持 OpenGL 的窗口环境。仓库通过 GitHub Actions 编译三端程序和 WebAssembly。原生端使用 winit、glutin 和 glow，无游戏引擎。离屏输出采用隐藏的 GL 窗口，Linux 无桌面环境可参考 [Studio](.github/workflows/studio.yml) 使用 Xvfb 和 Mesa。

```sh
cargo build --release --locked
./target/release/firefly
./target/release/firefly --render-still portrait.png --preset face \
  --expression gentle --lighting studio --wind soft --size 1280x1600 --quality ultra
./target/release/firefly --render-turntable frames --frames 180 --fps 30 \
  --size 960x1200 --quality high
```

| 命令行参数 | 用法 |
| --- | --- |
| `--inspect` | 打印主模型结构并退出 |
| `--render-still FILE.png` | 导出单张静帧 |
| `--render-turntable DIR` | 导出环绕序列，与单帧选项互斥 |
| `--frames N --fps N` | 默认 180 帧、30 fps |
| `--frame-start N --frame-end N` | 序列分段，含起点、不含终点 |
| `--preset` | full、waist、face、back |
| `--azimuth DEGREES` | 覆盖预设方位角 |
| `--expression` | gentle、smile、shy、firm、surprised、relaxed |
| `--wind` | still、soft、night |
| `--lighting` | studio、golden、night |
| `--quality` | auto、ultra、high、medium、low |
| `--size WxH` | 默认 864x1080，每边 32–8192 |
| `--time SECONDS` | 预推进模拟，0–600 秒 |
| `--no-particles` | 关闭萤火 |
| `--smoke` | 窗口和画质切换自检 |

## 实现与验收

[待机](src/core/motion.rs) 以 60 Hz 更新呼吸、肩颈、骨盆和腕指。双脚由两段式 IK 固定，视线跟随只影响眼球和轻微转头。六种神情由 [PMX 原生 Morph 混合](src/core/pupil.rs)得到。[弹簧](src/core/spring.rs)驱动头发、蝴蝶结、肩带和裙褶，配合[裙摆接触修正](src/core/skirt.rs)。环绕预览采用周期信号，并在录制前预热弹簧。

[渲染器](src/renderer/draw_gl.rs) 共用单模型静态索引与动态顶点缓冲。单次打包蒙皮、焊接描边法线和柔化面部法线。相机空间深度差用于窄轮廓光，发束深度用于刘海阴影，色阶按材质与舞台调节。HDR 场景经过 MSAA 解析、电影滤波、辉光和 sRGB 编码。暂停时复用角色顶点，光源与姿态不变时复用光源阴影。

- [三端构建](.github/workflows/ci.yml) 执行格式、Clippy、单元与模型集成测试，发布 Linux、Windows、macOS Universal 和 Web 运行包。
- [安卓 APK 构建](.github/workflows/android.yml) 通过 Android NDK 交叉编译纯 Rust `aarch64-linux-android` OpenGL ES 3.0 引擎（`libfirefly.so`），打包星穹档案原生触控界面并签名发布 `firefly-Android-arm64.apk`。
- [Pages 部署](.github/workflows/deploy-pages.yml) 在 Chromium 验证 WebGL 2、面板、拍照和纯净模式，再检查线上版本。
- [Studio 验收](.github/workflows/studio.yml) 手动运行，输出 23 张静帧（含八个 1920×1080 方位）、五张浏览器截图和 6 秒环绕视频。只需要静帧时可勾选 `stills_only`。

## 署名与使用限制

原创代码与着色器采用 [Apache-2.0](LICENSE)。感谢 [Robin in C](https://github.com/maracchi-konoenmuda/12-11-2026-Robin-in-C) 的架构参考。相关版权声明见 [NOTICE](NOTICE)。

流萤模型编辑为神帝宇，角色、模型及贴图版权归 miHoYo / HoYoverse 所有，均不适用 Apache-2.0，仅限非商业同人学习与实时渲染技术展示。该模型的使用规则禁止二次配布及商业用途，完整条款以作者随模型提供的说明为准。游戏及角色名称仅用于识别兼容对象，项目与官方无隶属或背书关系。

### 模之屋借物表示例

> 【模型】《崩坏：星穹铁道》流萤 3.0<br>
> 【模型版权】miHoYo<br>
> 【模型发布】模之屋《崩坏：星穹铁道》官方发布<br>
> 【模型编辑】神帝宇<br>
> 【渲染与待机】firefly-rs

使用模型时请书写完整借物表，并按实际借用情况补齐镜头及其他素材的署名。请遵守模之屋原配布页的全部条款。该模型允许修改，禁止商用、禁止二次配布、禁止用于制作视频之外的用途。模型修改后仍须遵守原条款。需要交互展示或其他用途时请先取得相应授权。Apache-2.0 只适用于代码，不授予任何模型或贴图使用权。
