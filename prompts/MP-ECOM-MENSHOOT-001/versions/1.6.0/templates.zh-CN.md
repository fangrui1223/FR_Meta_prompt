# 1.6.0 任务模板
稳定引用：MP-ECOM-MENSHOOT-001@1.6.0#zh-CN。

首选两个文本模板：
- quick-start.zh-CN.txt：首次只填实际生图模型；本次要求与细节按需填写。
- next-turn.zh-CN.txt：粘贴最新resume_packet完整对象，填写本轮OPERATION；不要自行维护包内状态。

也提供等价quick-start-template.json和resume-turn-template.json。unknown/空字符串/null均是未填写占位，不是实际模型、操作或有效续接包。文本模板里的方括号说明应替换为实际内容。无细节可删去或留空对应区域，续接缺省表示继承。

可用操作：
- 批准主样片候选2，作为A01并继续验证。
- 批准验证候选1，继续补齐整组。
- 仅批准主样片候选2，暂不继续。
- 审核本轮附图；已收镜头保持不变。
- 收下03-2、04-1；05按原条件再出两张。
- 新增图5：领口细节，重新生成主样片。（图号必须真实。）
候选简称只有唯一时可用；文件名变化时补“文件xxx对应R1-01-2”。这些例句不是用户已经作出的批准。

兼容入口保留原四个JSON：
- batch-template.json：原PLAN批次表。
- continuation-template.json：原EXPAND/VERIFY表，需真实批准与完整前序输出。
- validation-approval-template.json：原验证批准片段，供既有接入方使用。
- review-template.json：原审核表，使用时正确保留已有批准与收片。
日常操作使用简化入口，不需要再拼上述片段。不得同时带相互冲突的新包与空旧表。

resume-packet.schema.json只描述生成的续接包结构，不是用户需要填写的模板。未知部位仍保留；图片列表不证明本轮收到图片。新协议只接受本版包；完整1.5.0前序输出可通过旧契约迁移，缺什么只补什么。
