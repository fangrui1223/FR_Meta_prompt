# 校验记录

日期：2026-09-18。
引用：MP-ECOM-MENSHOOT-001@1.2.0#zh-CN / MP-ECOM-MENSHOOT-001@1.2.0#en-US。
生命周期draft；初始视觉测试状态untested。

- scripts/Test-PromptRepository.ps1：3559 checks，0 warnings，0 errors，passed。
- 双语正文SHA-256与manifest一致；版本、draft状态、注册路径、JSON可解析性和supporting_files完整性通过检查。
- 父版1.1.0及历史1.0.0合计26个文件，与新建版本前的SHA-256快照完全一致。
- 11个测试证据文件（原GPT输出、8张实际参考、2张候选）与保存的SHA-256一致。原始材料未改写，原图由Git LFS跟踪。
- 当前三个阶段JSON输入模板均无MAX_REFERENCE_IMAGES、ASPECT_RATIO、RESOLUTION字段。双语母版无2:3、2K等默认输出规格，也未写入本批商品观察结论。
- 复测目录4份实际发送文本逐一验证：前缀是本版中文母版原文，后面只接同版本任务模板参数，没有附加识图答案；JSON可解析，REVISION=2，旧参数字段不存在。
- git diff --check通过；原始GPT输出单独关闭换行归一化以保留字节，其历史尺寸参数仅作为原始证据保存。
- 双语语义人工复核覆盖：GPT自行提取结构、逐镜头传递、实际附件核对、穿法与遮挡、移除尺寸阻断、保留实际模型记录和两次人工批准。无动作卡/版型卡绑定，不适用资源新鲜度检查。

复测入口：C:/Users/fangr/Pictures/AI-测试区/09.18测试/_流程测试包_SHOOT-20260918-001/_1.2.0复测包/01_发给GPT55_整组规划与主样片.txt。

没有实际调用GPT-5.5或生图后端验证1.2.0。原始输出自报1.0.0，仅用于本次迭代诊断；两个候选只覆盖镜头01，不能报告整组稳定性。没有新增或改写正式Case/Run及人工评分。
