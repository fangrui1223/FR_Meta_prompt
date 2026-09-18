# 1.1.0 变更依据

日期：2026-09-18。引用：MP-ECOM-MENSHOOT-001@1.1.0#zh-CN / MP-ECOM-MENSHOOT-001@1.1.0#en-US。父版本：1.0.0。

用户提供了GPT-5.5在自由画布上执行PLAN后的截图，其中列出了未知的IMAGE_BACKEND和空的MAX_REFERENCE_IMAGES。未取得完整输出，不能据截图声称已完成全量评估。随后用户明确要求：“移除这个MAX_REFERENCE_IMAGES，我要填写上限干什么，不要那么多参考图。”

本次只落实该变更：移除手填参考图上限和上限未知导致的阻断；以四类主参考为基础，扩展加固定样片，细节图按当前镜头证据需要选择，不默认全部传入。没有预先指定当前商品、场景或搭配的视觉内容，继续由GPT按本批图像分析。

保留实际生图后端、画幅与分辨率参数；保留主样片与验证图的人工批准条件；保留逐调用图片编号和必要商品证据。实际平台若返回附件数量错误，再根据该实际错误调整，不要求用户在PLAN之前查上限。

这是普通非资源型迭代，没有绑定或修改动作卡/版型卡。没有新增Case、Run或评分。本版还未运行GPT-5.5或生图，视觉效果和稳定性未验证。1.0.0文件保持不变。

English: User-requested removal of the manual reference-count setting and its readiness gate, with fewer unnecessary per-shot attachments. The screenshot is partial evidence, not a full evaluated run. This ordinary bilingual draft retains other parameters and approval gates and has not been visually tested.
