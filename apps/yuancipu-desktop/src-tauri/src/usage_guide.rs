use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Editable presentation only. Never changes a version's execution contract.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct UsageGuide {
    #[serde(alias = "referenceOrder")]
    pub reference_order: String,
    pub instructions: String,
}

impl UsageGuide {
    pub fn normalized(self) -> Self {
        Self {
            reference_order: self.reference_order.trim().into(),
            instructions: self.instructions.trim().into(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.reference_order.trim().is_empty() || self.reference_order.chars().count() > 4_000 {
            return Err("参考图顺序必须为 1—4000 个字符。".into());
        }
        if self.instructions.chars().count() > 10_000 {
            return Err("使用方式不能超过 10000 个字符。".into());
        }
        Ok(())
    }
}

pub fn resolve(manifest: &Value, annotation: Option<&UsageGuide>) -> (Option<UsageGuide>, Option<String>) {
    if let Some(guide) = annotation.filter(|guide| guide.validate().is_ok()) {
        return (Some(guide.clone()), Some("management".into()));
    }
    let guide = infer(manifest);
    let source = guide.as_ref().map(|_| "contract".into());
    (guide, source)
}

/// Only explicit numbered slots are usable. An unordered role inventory, a count,
/// or the parent version cannot establish this version's attachment order.
/// Conflicting slot declarations or counts fall back to a reviewed guide.
pub fn infer(manifest: &Value) -> Option<UsageGuide> {
    let input = manifest.get("input_contract")?.as_object()?;
    // Different reasoning/generation maps and named, variable stage attachments
    // require a reviewed guide rather than a single inferred order.
    if input.get("separate_attachment_maps_required").and_then(Value::as_bool) == Some(true)
        || input.get("clean_background_plate").is_some()
        || input.get("sample_generation_inputs").is_some()
        || input.get("expansion_generation_inputs").is_some()
        || input.get("final_generation_inputs").is_some()
    {
        return None;
    }
    let mut slots = BTreeMap::new();
    if let Some(roles) = input.get("image_roles").and_then(Value::as_object) {
        for (key, role) in roles {
            let index = numbered_slot(key)?;
            if slots.insert(index, role_label(role.as_str()?)).is_some() { return None; }
        }
    } else {
        for (key, value) in input {
            if let Some(index) = numbered_slot(key) {
                if slots.insert(index, role_label(value.as_str()?)).is_some() { return None; }
            } else if let Some(index) = value.as_str().and_then(image_number) {
                if slots.insert(index, role_label(key)).is_some() { return None; }
            }
        }
    }
    if slots.is_empty() || slots.keys().copied().ne(1..=slots.len()) {
        return None;
    }
    if ["minimum_reference_count", "fixed_main_reference_count", "reference_count"]
        .iter().filter_map(|key| input.get(*key).and_then(Value::as_u64))
        .any(|count| count as usize != slots.len()) {
        return None;
    }
    let mut order: Vec<String> = slots.iter().map(|(index, role)| format!("图{index}＝{role}")).collect();
    let mut instructions = Vec::new();
    let optional_start = input.get("optional_detail_references")
        .and_then(|details| details.get("start_index")).and_then(Value::as_u64)
        .or_else(|| input.get("optional_detail_start_index").and_then(Value::as_u64))
        .or_else(|| input.iter().find_map(|(key, value)| {
            if !value.as_str()?.starts_with("Optional ") { return None; }
            key.strip_prefix("image_")?.strip_suffix("_and_later")?.parse::<u64>().ok()
        }));
    if let Some(index) = optional_start {
        if index as usize != slots.len() + 1 { return None; }
        order.push(format!("图{index}及以后（可选）＝局部细节参考"));
        instructions.push("可选补图的用途按本批实际内容与用户说明确定。".into());
    }
    if input.get("batch_variation_code_required").and_then(Value::as_bool) == Some(true) {
        let format = input.get("batch_variation_code_format").and_then(Value::as_str)
            .unwrap_or("按正文要求填写批次变体码");
        instructions.push(format!("同时填写批次变体码：{format}。"));
    }
    if input.get("embedded_fit_card_required").and_then(Value::as_bool) == Some(true) {
        instructions.push("使用包含内嵌版型卡与批次配置的完整正文；版型卡不是额外图片。".into());
    }
    if ["all_references_visible_to_both_models", "same_ordered_images_shared_with_reasoning_and_image_models"]
        .iter().any(|key| input.get(*key).and_then(Value::as_bool) == Some(true)) {
        instructions.push("推理与生图均按以上顺序提供参考图。".into());
    }
    if let Some(count) = crate::indexer::manifest_output_count(manifest) {
        instructions.push(format!("输出{count}条提示词；按对应提示词分别生成。"));
    }
    instructions.push("以上顺序来自本版输入契约；完整操作和限制以本版正文为准。".into());
    let guide = UsageGuide { reference_order: order.join("\n"), instructions: instructions.join("\n") };
    guide.validate().ok()?;
    Some(guide)
}

fn numbered_slot(key: &str) -> Option<usize> {
    key.strip_prefix("image_")?.strip_suffix("_authority")
        .unwrap_or(key.strip_prefix("image_")?).parse::<usize>().ok().filter(|index| *index > 0)
}

fn image_number(value: &str) -> Option<usize> {
    value.strip_prefix("Image ")?.parse::<usize>().ok().filter(|index| *index > 0)
}

fn role_label(role: &str) -> String {
    match role {
        "identity_only" | "identity_reference" | "person_identity" | "model_identity" => "人物身份".into(),
        "hero_top_product_only" => "上衣产品".into(),
        "core_trouser_product_reference" => "裤装产品".into(),
        "complete_outfit_only" | "complete_styling_reference" => "完整搭配".into(),
        "fixed_visual_master_only" => "场景光影／固定视觉母版".into(),
        "photographic_style_reference" => "摄影风格".into(),
        "lighting_and_shadow_reference" => "布光与投影".into(),
        "worn_fit_only" | "top_fit_visual_only" => "上身版型参考".into(),
        // Keep unknown descriptions verbatim; a keyword heuristic can conflate
        // an editing base with an identity-only or product-only image.
        _ => role.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_numeric_slots_and_optional_details_without_fixed_six_image_template() {
        let guide = infer(&json!({"input_contract": {
            "image_roles": {"image_3":"complete_outfit_only", "image_1":"identity_only", "image_2":"hero_top_product_only"},
            "reference_count":3, "optional_detail_references":{"start_index":4}
        }})).unwrap();
        assert_eq!(guide.reference_order, "图1＝人物身份\n图2＝上衣产品\n图3＝完整搭配\n图4及以后（可选）＝局部细节参考");
    }

    #[test]
    fn refuses_counts_unordered_roles_gaps_and_stage_dependent_attachments() {
        for contract in [
            json!({"reference_count":4}),
            json!({"reference_roles":["identity","product"],"fixed_main_reference_count":2}),
            json!({"image_roles":{"image_1":"identity_only","image_3":"hero_top_product_only"}}),
            json!({"image_roles":{"image_1":"identity_only"},"reference_count":2}),
            json!({"image_1":"identity", "image_1_authority":"product"}),
            json!({"image_1":"identity", "fixed_main_reference_count":1,"reference_count":2}),
            json!({"image_roles":{"image_1":"identity_only"},"optional_detail_references":{"start_index":4}}),
            json!({"image_1":"identity", "separate_attachment_maps_required":true}),
            json!({"image_1":"identity", "expansion_generation_inputs":"append A01"}),
        ] {
            assert!(infer(&json!({"input_contract":contract})).is_none());
        }
    }

    #[test]
    fn manual_guide_wins_and_unknown_roles_are_never_guessed() {
        let manifest = json!({"input_contract":{"image_1":"new workflow, unspecified authority"}});
        let manual = UsageGuide { reference_order:"底图 → 产品；扩展时追加确认图".into(), instructions:"自定义两阶段用法".into() };
        assert_eq!(resolve(&manifest,Some(&manual)),(Some(manual),Some("management".into())));
        let (automatic, source) = resolve(&manifest,None);
        assert_eq!(source.as_deref(),Some("contract"));
        assert!(automatic.unwrap().reference_order.contains("new workflow, unspecified authority"));
    }

    #[test]
    fn accepts_legacy_management_and_round_trips_freeform_multistage_guides() {
        let guide: UsageGuide = serde_json::from_value(json!({"referenceOrder":"图1＝底图\n最后追加分镜", "instructions":"阶段一\n阶段二"})).unwrap();
        assert!(guide.validate().is_ok());
        assert_eq!(serde_json::to_value(guide).unwrap()["reference_order"],"图1＝底图\n最后追加分镜");
        assert!(UsageGuide { reference_order:" ".into(), instructions:String::new() }.validate().is_err());
    }

    #[test]
    fn reads_explicit_optional_tail_and_six_prompt_output_count() {
        let guide = infer(&json!({"input_contract":{
            "image_1":"editing base", "image_2":"product", "minimum_reference_count":2,
            "image_3_and_later":"Optional local product-detail supplements"
        },"output_contract":{"standalone_prompt_count":6}})).unwrap();
        assert!(guide.reference_order.contains("图3及以后（可选）"));
        assert!(guide.instructions.contains("输出6条提示词"));
    }
}
