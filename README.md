# MECHA CLASH · 钢核对决

一款完全由 **Rust + WebAssembly** 驱动的复古像素机甲格斗游戏。两台机甲、四层生命结构、完整的移动/攻击/防御/弹反/爆发系统，以及一个**在浏览器里持续自主进化**的神经网络 AI 对战竞技场。

所有画面（机甲、城市、霓虹、雨、特效、字体）均由 Rust 程序化绘制，**不依赖任何图片素材**。

![标题画面](docs/screenshots/title.png)

## 在线试玩

**在线试玩：<https://mecha-clash.pages.dev>**

源码仓库：<https://github.com/yylsszx/mecha-clash>

## 截图

| 战斗 | AI 竞技场 |
| --- | --- |
| ![战斗](docs/screenshots/fight.png) | ![竞技场](docs/screenshots/arena.png) |

| AI 实验室 | 胜利结算 |
| --- | --- |
| ![AI LAB](docs/screenshots/lab.png) | ![胜利](docs/screenshots/victory.png) |

## 核心特性

- **两台风格迥异的机甲**：重装机甲 `VULCAN R-01` 与高速机甲 `WRAITH S-09`，拥有独立调色板、骨架动画与武器。
- **四层生命结构**：护盾 → 装甲（3 层）→ 机体 → 核心，逐层破碎并触发不同状态与演出。
- **完整格斗系统**：三段轻击连段、重击浮空、下段扫击、冲刺攻击、空中攻击、蓄力射击、格挡、精准弹反、SURGE 爆发。
- **资源管理**：热量（过热锁死）、推进（冲刺）、SURGE 能量（爆发）。
- **三局两胜**：60 秒一局，时间到按剩余生命判定，平局进入 20 秒突然死亡。
- **打击感**：hitstop、屏幕震动、慢动作 K.O.、伤害数字、连击计数、粒子火花与装甲碎片。
- **神经进化 AI**：32→32→24→8 的 MLP，2048 个参数，浏览器内以进化策略训练，冠军权重自动保存到 localStorage。
- **多种模式**：VS CPU、本地双人对战、AI ARENA（观战 + 实时训练）、AI LAB（代数/适应度/网络可视化）、HOW TO PLAY。
- **纯 Rust 核心**：物理、状态机、战斗结算、AI、渲染全部在 Rust 中；JS 仅负责事件转发与 localStorage 胶水。

## 本地运行

```bash
# 需要 Rust 与 wasm-pack
./build.sh
cd web
python3 -m http.server 8080
# 打开 http://localhost:8080
```

## 构建

```bash
wasm-pack build --target web --release --out-dir web/pkg --out-name mecha_clash
```

产物位于 `web/pkg/`，`web/` 目录即为可部署的静态站点。

## 部署到 Cloudflare Pages

```bash
npx wrangler pages deploy web --project-name mecha-clash
```

首次使用需要 `wrangler login` 或设置 `CLOUDFLARE_API_TOKEN`。

## 操作

| 玩家 1 | 按键 | 玩家 2 | 按键 |
| --- | --- | --- | --- |
| 移动 | `A` / `D` | 移动 | `←` / `→` |
| 跳跃 / 二段跳 | `W` / `Space` | 跳跃 | `↑` |
| 下蹲 / 快速下落 / 穿平台 | `S` | 下蹲 | `↓` |
| 轻击（可连段） | `J` | 轻击 | `,` |
| 重击 | `K` | 重击 | `.` |
| 射击（长按蓄力） | `L` | 射击 | `/` |
| 格挡 / 弹反 | `U` | 格挡 | `;` |
| SURGE 爆发 | `I` | SURGE | `'` |
| 冲刺 / 空中冲刺 | `Shift` | 冲刺 | `Right Shift` |

菜单：方向键 / `WASD` 选择，`Enter` 确认，`Esc` 返回/暂停。

## 目录结构

```
mecha-clash/
├── src/
│   ├── math.rs          # 向量、矩形、缓动、哈希
│   ├── rng.rs           # xorshift64* 确定性随机
│   ├── input.rs         # 抽象输入与边沿检测
│   ├── font.rs          # 5x7 位图字体
│   ├── pixel.rs         # Canvas 像素绘制原语
│   ├── mecha.rs         # 机甲属性、状态机、帧数据
│   ├── game.rs          # 对局、回合、命中结算、镜头、摄像机
│   ├── particles.rs     # 粒子与特效
│   ├── stage.rs         # 舞台几何与程序化视差背景
│   ├── ai.rs            # 神经网络、策略、进化训练器
│   ├── render.rs        # 机甲骨架渲染、HUD、菜单
│   ├── app.rs           # 应用状态机、模式、输入映射
│   └── lib.rs           # WASM 导出
├── web/
│   ├── index.html
│   ├── main.js          # 事件转发 + 动画循环 + 存档胶水
│   ├── style.css        # CRT 外壳与响应式布局
│   └── pkg/             # wasm-pack 构建产物
├── docs/
│   ├── GAME_DESIGN.md
│   ├── ARCHITECTURE.md
│   ├── ASSET_PIPELINE.md
│   ├── AI.md
│   └── screenshots/
├── build.sh
└── Cargo.toml
```

## 文档

- [游戏玩法设计](docs/GAME_DESIGN.md)
- [核心代码结构](docs/ARCHITECTURE.md)
- [复杂素材方案](docs/ASSET_PIPELINE.md)
- [神经进化 AI](docs/AI.md)

## 技术栈

- Rust 1.100 / `wasm-bindgen` / `web-sys`
- Canvas 2D，512×288 内部分辨率，整数倍放大，`image-rendering: pixelated`
- 无运行时依赖（除 wasm-bindgen 胶水），无外部图片、字体或音频资源
- Cloudflare Pages 静态托管

## License

MIT
