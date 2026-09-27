# 动作卡自然承重方案采用记录

用户于2026-09-18确认采用。目标是身体自然把重量放下来；肩胯曲线随受力适度变化。此前用户定性偏好B预览，随后确认收敛“明显单腿承重”的修订方案。

## 实际变更

- [独立规范修订5](resource-standards/FR-RESOURCE-CARD/5.md)：保留移除原生景别与可见范围、制卡时一次补齐并记录推断依据；补全站姿采用自然主要承重、另一腿原位轻微放松、双脚自然落地。
- 不主动添加抬脚、抬跟、点脚、交叉、刻意外伸或明显屈膝。肩颈、腕指、头部与表情延续参考状态；坐姿、倚靠、动态和已可见腿部动作按实际支撑处理。
- 当前试点：ACT-POSE-0003 revision 4、ACT-POSE-0026 revision 6、ACT-POSE-0036 revision 4；ACT-POSE-0029 revision 2保留可见腿部动作。其他卡未批量迁移。
- 软件整理指令同步规范；新双语草稿为MP-ECOM-TOPS-001@8.1.16#zh-CN与MP-ECOM-TOPS-001@8.1.16#en-US，父版8.1.15。
- 同一资源编译器读取当前稳定ID，保持9张动作及顺序、FIT-CARD-0003 revision 2、V01、四图职责和九机位。只编辑新草稿source/rules下的双语50/80/90规则，由编译器生成模块与完整正文。

## 证据与保存

[B预览对照](../workbench/drafts/planted-b-pilot-20260918/REPORT.md)为三张直接动作文本图，用户偏好是定性结论。正式采用文本又将“明显”收敛为自然落重；本次没有新增生图，不能将此前预览等同于最终文本实测。四图生产流程与稳定性仍未评估。

[采用记录与前后快照](../workbench/drafts/natural-weight-adoption-20260918/adoption.json)保存确认目标、当前卡修订、原文保护摘要及验证结果。7.5.0、8.1.14、8.1.15完整版本和A/B试图保留。每张卡保存一次可撤销前态。

## 验证

- 资源相关Rust测试：49通过、0失败、2忽略。
- 前端类型检查与production构建、Rust release构建通过；链接器有一条创建库文件的信息提示。
- 仓库校验3982项、接口契约24811项，均0警告0错误；资源组合1687项通过。
- 使用交付包内程序运行Test-MetaPromptResourceFreshness.ps1，8.1.16通过；依赖摘要sha256:d43c4fb4199234fedca6934fe02967658916cdc271c3afa1f5cc3493a2157a7f。
- 228个历史文件摘要保持一致；三张卡的朝向、双臂接触、头部、表情、发丝、物理条件及遮挡字段保持。
- 本轮验证为编译与无界面资源接口检查；未进行原生窗口交互或新增图像验证。

## 交付

[元词谱r14自然承重便携包](../apps/yuancipu-desktop/output/portable/元词谱-0.1.0-Windows-x64-r14-natural-weight.zip)。ZIP SHA-256：sha256:83743f41b07029b3b00e90951d652228beb19d3b047e1baa1fd2bbbfbc55b296。

- [MP-ECOM-TOPS-001@8.1.16#zh-CN](../prompts/MP-ECOM-TOPS-001/versions/8.1.16/prompt.zh-CN.md)
- [MP-ECOM-TOPS-001@8.1.16#en-US](../prompts/MP-ECOM-TOPS-001/versions/8.1.16/prompt.en-US.md)

资源维护规范与试点当前卡已采用；新Prompt保持draft/untested。
