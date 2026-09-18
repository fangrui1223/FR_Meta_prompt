# 1.0.0 主样片测试诊断与 1.2.0 迭代依据

日期：2026-09-18。

- 实测输出自报引用：MP-ECOM-MENSHOOT-001@1.0.0#zh-CN。
- 新版父引用：MP-ECOM-MENSHOOT-001@1.1.0#zh-CN；它已经移除了手填参考图上限。
- 新版引用：MP-ECOM-MENSHOOT-001@1.2.0#zh-CN / MP-ECOM-MENSHOOT-001@1.2.0#en-US。
- 输入来源：用户提供的 02_GPT输出 文件夹，原始 GPT JSON 文本及两张 JPEG 原样保存在 evidence 中；原始文件未改写。

## 测试范围与已确认事实

这是同一个 shot_id=01 的两个主样片候选，不是完成了两个不同镜头。按用户说明的文件排列映射：01.jpg 对应 C01，02.jpg 对应 C02；不按文件修改时间排序。

计划 8 个镜头，已生成 1 个不同镜头、2 张候选，镜头覆盖率 1/8=12.5%。镜头 02—08 为 not_generated，不因它们未生成而扣本次视觉质量分。用户明确指出两张领口都不正确；未提供数值评分或主样片批准，故不虚构 human-score 或已接受成片。

用户进一步确认：生图节点实际连接原来的 8 张图，顺序为模特、产品正背、搭配、场景、领口、袖口、下摆、面料。细节参考没有被漏接。GPT 输出 parameters.backend 写 NanoBanana 2；实际节点全名和后台调用日志未独立核验。本报告不据此比较不同后端。

## 可见结果

| 位置 | 原始证据与结果 | 结论来源 |
| --- | --- | --- |
| 两张领口 | 原始领口图可见上下叠覆层次、下方露出的罗纹区域及斜向边缘关系。两张结果简化为普通环形高领，缺少该可见结构。这里描述画面，不据单张局部图断言裁片工艺或固定非对称版型。 | 用户明确指出错误；AI 图像复核一致 |
| 01 腰部与下摆 | 裤腰完整露出，上衣呈塞入效果；完整下摆罗纹没有按提示词的自然垂落要求展现。 | AI 观察；违反该候选已写明的穿法 |
| 02 腰部与下摆 | 裤腰露出，下方又出现横跨裤子的灰色罗纹衣摆带，衣身至下摆的连续关系异常。 | AI 观察；建议整张重生 |
| 人物与场景 | 两张具有相近人物外观和庭院光影。商品结构已失败，不能以这部分观感抵消，也不据两张证明人物或场景稳定率。 | 仅限本次可见结果 |

建议：两张均不作扩展主样片。保留原图，修正流程后从 PLAN 重新生成候选，尚不进入 VERIFY/BATCH。该建议不是替用户补写批准或数值评分。

## 分层诊断

### 元提示词约束

1.0.0 已要求产品原图权威和结构准确，但没有明确要求从图片提取“区别于普通同类款式”的形状关系，并逐镜头检查这些关系是否进入生成文本。这个缺口需要通用规则修订，不能用预填本件商品的结构描述代替 GPT 的识图。

旧版画幅、分辨率以及更早的数量上限确认增加了配置阻断。用户明确要求取消；本次按要求移除，不把取消参数宣称为领口失真修复。

### GPT 推理输出

原始 JSON 把产品称为“高领/半高翻领”，D01 仅概括为“高领/翻领结构”“领根处也有罗纹过渡”。两条生图 prompt 均只描述“高领为密集竖向罗纹，翻折感明确，领根有罗纹过渡”，未传递可见叠覆和边缘走向。允许穿法中还有“翻折/立起”的选择，进一步混合了不同结构外观。

两条文本同时强调裤腰/搭配细节与自然不塞衣摆，却未明确被遮住的裤腰不必露出。这可能增加执行歧义，但不能由两张图证明它是腰部异常的唯一原因。

附件记录也不可靠：input_images 第 6 张写 086A4295.jpg，却说明为袖口；实际袖口源为 086A4299.jpg。第 7 张写 086A4296.jpg，实际使用的下摆源为 086A4295.jpg。第 8 张写 086A4303.jpg，却在 prompt 称作面料，实际面料源为 086A4297.jpg；而它自己对 D07 的具体部位又写 unknown。还登记了超出本次 8 张的文件，可能受先前素材清单影响，不能视为已观察到的证据。

根据用户确认，实际传图顺序与 prompt 中八个部位用途一致，所以错误文件名是输出追溯与映射问题，不能当成此次实际错接图的证据。

### 生图执行

真实输入已包含领口参考，两张仍未保留该结构；自然垂落、不塞衣摆的文字要求也没有可靠实现。文本丢失结构信息和结果失真同时存在。没有控制变量复测、后台日志或替代后端对照，无法量化推理和生成各自责任，也不能声称生图后端一定能通过改词解决。

## 1.2.0 的实际修改

1. 延续 1.1.0 的参考图精简方式，不引入数量上限。取消画幅比例、像素尺寸、分辨率的输入字段、默认值和未确认导致的阻断；平台节点自行设置。保留实际模型名称与既有两次样片批准。
2. 在既有 PLAN 中由 GPT 建立 product_signature，并为镜头选择 must_preserve_feature_ids；将具体可见形状关系传入相应 prompt，同镜头候选保持商品描述一致。品类名称不能替代结构，不把模糊猜测写成多个可选款式。
3. 核对实际附件与素材清单，按真实内容绑定文件、部位和逐调用编号；未收到的图片不虚构观察，unknown 不在下游变为确定事实。
4. 衣物连接与遮挡遵从所选穿法，不强行展示本应被遮住的搭配细节。验收先逐项比较关键结构，再检查衣身连续性和穿法。
5. 这些规则中不嵌入这件灰色针织衫、此模特或庭院的具体观察；这些结论仅保留在本诊断证据中。没有增加人工确认节点或默认裁剪、拼图、蒙版操作。

## 验证边界与后续

1.2.0 为普通非资源型双语 draft，无动作卡/版型卡变更。未实际调用 GPT-5.5 或生图模型测试 1.2.0，仍为 untested；以上 solved_issues 仅指规则、模板和文档修订，视觉改善尚待验证。

复测保持原来的 8 张输入，由 GPT 自己选当前生图所需证据和描述。先检查它是否识别并传递关键结构，再按照它的 input_images 和 prompt 生成新的主样片候选；仍由人工决定是否批准。不手动补写本件领口“答案”，否则无法判断新版元提示词的作用。

两条不同候选提示词的单次结果不满足稳定性评估条件，stability=not_assessed。此目录是版本迭代证据附件，不是已登记的 Case/Run，也没有新增或覆盖 AI/人工评分。旧版 1.0.0、1.1.0 文件保持原样。

English: The supplied output identifies the tested prompt as 1.0.0. Both files are candidates of shot 01 (one of eight planned shots), with collars rejected qualitatively by the user. The user confirmed all eight references were passed to the image node in the intended role order. The reasoning output omits distinctive visible collar relationships and has filename/content mapping errors, while generation also violates the requested hem wearing state. These observations do not establish a sole cause or backend superiority. Version 1.2.0 derives from 1.1.0, removes required output-dimension settings and their gates, and strengthens general structural analysis, prompt carry-through, actual attachment mapping and occlusion checks. It does not hardcode this garment or add human approval stages. No 1.2.0 model test or stability claim is made.
