# 7.7.0 通用局部参考推理草稿

父版本：MP-ECOM-TOPS-001@7.6.0#zh-CN / MP-ECOM-TOPS-001@7.6.0#en-US。
新版本：MP-ECOM-TOPS-001@7.7.0#zh-CN / MP-ECOM-TOPS-001@7.7.0#en-US，draft/untested。

只编辑双语 `rules/`；`modules/` 与完整 Prompt 由本版组装器生成。用户本次明确授权继续保留7.6.0的41张动作及轮换，例外只适用于7.7.0。`frozen/` 与 `provenance/` 保存父版字节，`preservation-map.json`机械复核每条规则差异。

重组：`py -3 -X utf8 prompts/MP-ECOM-TOPS-001/versions/7.7.0/source/build.py --write`。
检查：同一命令不加 `--write`。不会读取或改写当前动作资源，不宣称current freshness。原成品保留。

去除固定商品与图序用途示例；追加图无说明时仍读取，并仅在对应可靠时推理局部用途。准确图片引用、必要已解析事实及用户约束同步传给每段独立生图提示词；末尾只留实际说明空区，每批整体替换。
对照和限制见 `docs/TOPS_7_7_0_IMPLEMENTATION_RECORD.md`；视觉改善未验证。
