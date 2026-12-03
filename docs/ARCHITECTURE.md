# 核心代码结构

## 1. 总览

```
浏览器
  │  键盘 / 鼠标 / requestAnimationFrame
  ▼
web/main.js  ── 胶水：事件转发、动画循环、localStorage
  │
  ▼
src/lib.rs   ── WASM 导出（Game 包裹 App）
  │
  ▼
src/app.rs   ── 模式、菜单、输入映射、训练调度、渲染调度
  │
  ├── src/game.rs     ── 对局状态机、回合、命中、投射物、镜头
  │     ├── src/mecha.rs    ── 机甲属性、状态机、帧数据、资源
  │     ├── src/particles.rs── 粒子
  │     └── src/stage.rs     ── 舞台几何 + 程序化背景
  │
  ├── src/ai.rs       ── MLP、策略、进化训练器、脚本陪练
  │
  └── src/render.rs   ── 机甲骨架渲染、HUD、菜单
        ├── src/pixel.rs  ── Canvas 像素原语
        └── src/font.rs   ── 5x7 位图字体
```

## 2. 模块职责

| 模块 | 职责 | 关键类型 |
| --- | --- | --- |
| `math.rs` | 向量、矩形、缓动、确定性哈希 | `Vec2`, `Rect`, `clamp`, `lerp` |
| `rng.rs` | xorshift64*，保证训练可复现 | `Rng` |
| `input.rs` | 抽象按键状态与边沿检测 | `Input` |
| `font.rs` | ASCII 位图字体 | `FONT`, `glyph()` |
| `pixel.rs` | 矩形、像素线、发光、描边、文字 | `rect`, `limb`, `text` |
| `mecha.rs` | 属性、状态机、攻击帧数据、资源 | `Mecha`, `Kind`, `MoveDef`, `AttackKind` |
| `game.rs` | 对局、回合、命中结算、投射物、镜头 | `Match`, `Phase`, `Camera` |
| `particles.rs` | 视觉粒子，训练时自动关闭 | `Particles`, `PKind` |
| `stage.rs` | 地面/平台碰撞与视差背景 | `Stage`, `Platform` |
| `ai.rs` | 神经网络与神经进化 | `Policy`, `Trainer`, `observe`, `forward` |
| `render.rs` | 骨骼机甲、HUD、菜单 | `draw_mecha`, `draw_hud`, `draw_ai_lab` |
| `app.rs` | 应用状态机 | `App`, `Mode` |
| `lib.rs` | WASM 入口 | `Game` |

## 3. 主循环与确定性

- 浏览器传入真实 `dt`，`App::tick` 将其限制在 50ms 内。
- 战斗使用**固定 60Hz 步进**：`App` 累积时间，最多执行 5 个固定步，避免卡顿时的螺旋。
- 每个固定步：
  1. `Match::step` 计算按键边沿（`pressed` / `released`）；
  2. 更新两台机甲的状态机与物理；
  3. 推挤碰撞（pushbox）；
  4. 近战命中检测；
  5. 投射物移动与碰撞；
  6. 粒子更新；
  7. 镜头与横幅。
- 训练模式使用 `headless = true` 的 `Match`：关闭粒子与镜头，使同一段输入序列产生完全一致的结果。
- 随机数只用于视觉（粒子、镜头抖动），不影响战斗判定；训练与对局可复现。

## 4. 机甲状态机

`Mecha::update` 每帧执行：

1. 计时器衰减（无敌、过热、弹反窗口、冲刺冷却）。
2. 资源恢复（热量、推进、防御槽、护盾）。
3. 强制状态：K.O.、胜利、硬直、击倒、起身。
4. 朝向更新（攻击/防御/蓄力时锁定）。
5. 攻击推进与取消窗口。
6. 蓄力射击。
7. SURGE 激活。
8. 格挡与弹反窗口。
9. 跳跃/二段跳/穿平台。
10. 冲刺/空中冲刺。
11. 普通攻击、重击、下段、空中攻击。
12. 移动与重力积分。
13. 地面/平台/墙壁碰撞。

状态枚举：`Idle, Walk, Run, Jump, Fall, Dash, Guard, Charge, Attack, Hitstun, Launched, Knockdown, Getup, Ko, Victory`。

## 5. 命中结算

`Match::resolve_attacks` 对每个攻击者：

- 取当前攻击的矩形或 SURGE 半径；
- 与对方受击框（`hurtbox`）求交；
- 标记该攻击已命中，调用 `resolve_hit`。

`resolve_hit` 的优先级：

1. 无敌 → 忽略。
2. 弹反窗口 → 免伤，攻击者硬直。
3. 格挡 → 25% 伤害，防御槽消耗，可能破防。
4. 正常命中 → 伤害管线（护盾 → 装甲 → 机体 → 核心）。
5. 连击、硬直、击退、hitstop、震动、粒子、伤害数字。
6. 核心归零 → K.O.。

伤害管线位于 `apply_damage`，返回“实际造成伤害、护盾破碎、装甲破碎、核心暴露”四个结果，由调用方触发横幅与特效。

## 6. 渲染管线

`App::render`：

1. 清屏为深色。
2. `render_match`：
   - 天空/星/月/云（视差 0.03–0.08）
   - 远景城市（0.12）
   - 中景城市与霓虹广告（0.30）
   - 高速公路与车流（0.50）
   - 无人机（0.70）
   - 屋顶地面、平台、警示条、通风口
   - 两台机甲（骨架像素绘制）
   - 投射物、粒子、前景雨
   - 暗角
3. HUD（血条、热量、推进、SURGE、计时器、连击、AI 状态）。
4. 横幅。
5. 模式覆盖层（菜单/暂停/AI LAB/胜利）。
6. FPS。

所有绘制坐标四舍五入到整数像素，`imageSmoothingEnabled = false`，保证像素风。

## 7. WASM 绑定

`lib.rs` 导出 `Game`：

| 方法 | 说明 |
| --- | --- |
| `new(canvas)` | 创建上下文、初始化 App |
| `tick(dt)` | 推进一帧 |
| `render()` | 绘制 |
| `key(code, down)` | 键盘事件 |
| `mouse_move(x, y)` / `mouse_down(x, y)` | 鼠标（画布坐标 512×288） |
| `drain_save()` | 取出待保存的 AI 存档字符串 |
| `save_data()` / `load_data()` | 主动保存/读取 |
| `debug()` / `debug_ai()` | 开发调试 |

`web/main.js` 只做：

- `requestAnimationFrame` 循环与 `dt` 计算；
- 键盘/鼠标事件转发（阻止方向键与空格滚动）；
- 将 `drain_save()` 的字符串写入 `localStorage`；
- 整数倍缩放画布并处理全屏。

## 8. 构建

```bash
wasm-pack build --target web --release --out-dir web/pkg --out-name mecha_clash
```

- 目标 `wasm32-unknown-unknown`，`wasm-bindgen` 生成 JS 胶水。
- `wasm-opt = false`（离线环境不下载 binaryen）。
- Release 配置：`opt-level = 3`、`lto = true`、`codegen-units = 1`、`panic = "abort"`。
- 产物约 235 KB（未压缩），Cloudflare Pages 会自动 gzip/brotli。

## 9. 测试

`cargo test` 覆盖：

- 四层伤害顺序；
- 核心击毁触发 K.O.；
- 格挡减伤；
- 固定输入下两局模拟完全一致（确定性）；
- 推挤碰撞防止重叠；
- 神经网络前向输出形状与有限性；
- 观测的朝向相对性（左右侧对称）；
- 无头对局可完成；
- 基因组序列化往返。

## 10. 扩展点

- 新机甲：在 `Kind` 增加变体，补齐 `KindDef` 与调色板。
- 新招式：在 `AttackKind` 与 `move_def()` 增加条目，在 `Mecha::update` 接入输入。
- 新模式：在 `Mode` 增加变体，在 `App::tick` 与 `App::render` 增加分支。
- 外部美术：按 [素材方案](ASSET_PIPELINE.md) 的图集规范替换 `render::draw_mecha`。
- 音效：可在 `App` 中接入 WebAudio 合成器，在命中/射击/K.O. 处触发。
