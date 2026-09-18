# 校验记录

日期：2026-09-18。
引用：MP-ECOM-MENSHOOT-001@1.3.0#zh-CN / MP-ECOM-MENSHOOT-001@1.3.0#en-US。
状态draft；实际模型测试untested。

- scripts/Test-PromptRepository.ps1：3593 checks，0 warnings，0 errors，passed。
- 双语正文SHA-256、稳定引用、manifest、注册路径、supporting_files存在性和9个版本JSON解析通过。
- 1.0.0、1.1.0、1.2.0共53个历史文件，与创建1.3.0前的SHA-256快照一致。
- 11个继承原始证据文件与4个新增复测原始文件均与各自冻结校验值一致。原始材料不改写，局部对比另存。
- 4份实际发送文本前缀与本版中文母版完全一致，后面仅接同版任务JSON；REVISION=3，实际8张分析源文件存在。生图附件由GPT按任务选择。
- 输入模板和实际发送参数无MAX_REFERENCE_IMAGES、ASPECT_RATIO、RESOLUTION字段，批准保持null或pending。母版与实际输入均未预填本批商品特征及诊断答案。
- 双语语义复核覆盖逐图观察、重要基础结构、简单商品、当前图片事实、原图复核、两类附件集合、固定路径、一候选一任务、默认同词重复、原有阶段与批准条件。无资源绑定，不适用资源新鲜度检查。
- 提交检查通过：41个暂存文件仅含本次家族迭代、相关registry和属性；13张图片的LFS指针与原图哈希/字节数一致，3份原始文本暂存字节与磁盘一致，git diff --cached --check通过。

复测入口：C:/Users/fangr/Pictures/AI-测试区/09.18测试/_流程测试包_SHOOT-20260918-001/_1.3.0复测包/01_发给GPT55_整组规划与主样片.txt。

本次没有调用GPT-5.5或生图模型。规则和文件检查通过不证明视觉效果改善；跨商品通用性、扩展效果及整体稳定性待实测。没有登记虚构Case/Run、填写数值评分或代替人工批准。
