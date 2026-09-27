# 元词谱 Fluent 2 设计系统 V1

## 1. 目标

元词谱采用 Windows 原生感、低噪声、冷调蓝紫的 Fluent 2 视觉。所有可操作控件优先使用 `@fluentui/react-components` v9，图标使用可摇树优化的 `@fluentui/react-icons` SVG 组件，不加载远程字体或图标 CDN。

## 2. 主题

- 默认跟随 Windows `prefers-color-scheme`，第一版不提供手动主题覆盖。
- 品牌色使用 10—160 的完整紫蓝色阶，由 Fluent `createLightTheme/createDarkTheme` 生成语义令牌。
- 字体优先 `Segoe UI Variable Text`，中文回退 `Microsoft YaHei UI`。
- 正文与 UI 文案只使用中文；稳定引用、Prompt ID、Run ID 等技术标识保留原格式。
- 页面背景使用低对比径向层次，正式信息卡使用不透明或轻透明 Surface，确保图片和文字是视觉主角。

## 3. 形状与间距

- 普通控件圆角 10 px，主卡片 18 px，胶囊状态使用 999 px。
- 基础间距采用 4 px 倍数；页面主间距 24/34 px，卡片间距 14 px。
- 侧栏桌面宽 104 px，窄窗口宽 76 px；小于 620 px 时隐藏侧栏并由后续移动导航替代。
- 正式桌面最小窗口 960×640；允许纵向滚动，不允许横向溢出。

## 4. 状态语义

| 状态 | 颜色/表现 |
|---|---|
| 当前/选中 | 品牌紫前景 + 淡紫背景 |
| 已连接/通过 | 绿色前景 + 低饱和绿色背景 |
| 待处理 | 中性灰胶囊 |
| 风险/证据不足 | 后续使用 Fluent warning 语义色并保持可继续操作 |
| 错误/阻断 | 后续使用 Fluent danger 语义色和明确中文原因 |

满意度 SSS—C、Prompt/Skill 内容类型和草稿/发布状态不得只依赖颜色，必须同时显示文字或图标。

## 5. 图标与可访问性

- 家族：`GridRegular`
- 版本树：`BranchForkRegular`
- 对比：`BranchCompareRegular`
- 收件：`TrayItemAddRegular`
- 草稿：`DocumentEditRegular`
- 诊断：`DesktopPulseRegular`

导航按钮保留可见中文标签并设置明确 `aria-label`；当前页使用 `aria-current="page"`。键盘焦点、禁用状态和高对比行为由 Fluent 基础组件提供，定制样式不得移除焦点轮廓。

## 6. 已验证基线

- 1280×800 浅色与深色渲染通过。
- 960×640 无横向溢出；页面允许纵向滚动。
- Playwright 语义快照可定位主导航、标题、卡片和画布。
- 控制台 0 错误、0 警告。
