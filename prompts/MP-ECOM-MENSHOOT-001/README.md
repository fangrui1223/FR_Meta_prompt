# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。

为 RunningHub 上约 8 张一组的男装商品图编排任务。GPT-5.5 读取本批真实图片、规划全组并先出主样片提示词；人工确认后验证扩展，验证通过再从原图与固定样片独立生成其余镜头，最后逐图验收。

## 当前入口

- 中文母版：[MP-ECOM-MENSHOOT-001@1.2.0#zh-CN](versions/1.2.0/prompt.zh-CN.md)
- English equivalent: [MP-ECOM-MENSHOOT-001@1.2.0#en-US](versions/1.2.0/prompt.en-US.md)
- [RunningHub 使用说明](versions/1.2.0/runninghub-guide.zh-CN.md) / [English guide](versions/1.2.0/runninghub-guide.en-US.md)
- [任务模板说明](versions/1.2.0/templates.zh-CN.md) / [English forms guide](versions/1.2.0/templates.en-US.md)
- [原测试诊断与迭代依据](versions/1.2.0/iteration-evidence.md)

1.2.0 是普通非资源型双语 draft，未发布、未设为推荐。参考图上限、画幅、像素尺寸和分辨率不再作为必填输入或就绪前提；后几项在生图节点自行设置。GPT 从当前商品图提取关键结构并传入逐镜头提示词，不在通用规则中写死本次商品信息。

## 证据状态

用户提供的实际 GPT 输出标注 MP-ECOM-MENSHOOT-001@1.0.0#zh-CN，两张主样片候选属于同一镜头01。用户指出两张领口错误，并确认生图节点完整连接原来的8张参考且顺序正确。证据、候选映射及定性诊断保存在1.2.0的evidence目录中，不是1.2.0的生成结果，也不是已登记的正式Case/Run。

1.2.0 尚未经过实际模型调用；效果改善和稳定性未验证。1.1.0 只取消数量上限；它作为本次父版保留。1.0.0、1.1.0 的正文与原始版本记录均不修改。

## 使用边界

PLAN / EXPAND / REVIEW 共用一份母版；EXPAND 分 VERIFY 和 BATCH。每次用相应 JSON 模板指定阶段，不需要三套不同公共规则。模板是给推理模型的任务表，不是可直接导入 RunningHub 的工作流或 API 请求。

产品原图决定商品事实；确认样片决定本批上身版型与摄影风格。本家族无动作卡或版型卡绑定，没有更改 TOPFIT、REFSWAP、TOPS 等其他家族或资源规范。

历史：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md)。
