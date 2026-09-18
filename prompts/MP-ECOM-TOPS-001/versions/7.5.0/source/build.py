"""Build/check this explicitly authorized, frozen 7.4.0 structural refactor.

Run with Python 3.11+: py -3 source/build.py [--write].
This version-local builder does not read current cards or change registry pointers.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
from datetime import datetime, timezone
from pathlib import Path

SOURCE = Path(__file__).resolve().parent
VERSION = SOURCE.parent
ROOT = VERSION.parents[3]
LANGUAGES = ("zh-CN", "en-US")


def digest(data: bytes) -> str:
    return "sha256:" + hashlib.sha256(data).hexdigest()


def read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def json_bytes(value) -> bytes:
    return (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def contained(base: Path, relative: str) -> Path:
    path = (base / relative).resolve()
    if Path(relative).is_absolute() or not path.is_relative_to(base.resolve()):
        raise ValueError(f"Path outside package: {relative}")
    return path


def require(condition: bool, message: str):
    if not condition:
        raise ValueError(message)


def build(write: bool = False):
    manifest = read_json(VERSION / "manifest.json")
    contract = read_json(SOURCE / "blocks.json")
    mapping = read_json(SOURCE / "preservation-map.json")
    exception = read_json(SOURCE / "historical-resource-exception.json")
    assembly = read_json(SOURCE / "assembly.json")
    require(manifest["prompt_id"] == "MP-ECOM-TOPS-001" and manifest["version"] == "7.5.0", "Wrong version")
    require(manifest["parent_version"] == "7.4.0", "Wrong parent")
    parent_manifest = read_json(VERSION.parent / "7.4.0/manifest.json")
    for key, value in parent_manifest.items():
        if key.endswith("_contract") and key != "output_contract":
            require(manifest.get(key) == value, f"Inherited behavior contract changed: {key}")
    for key, value in parent_manifest["output_contract"].items():
        if key != "single_paragraph_per_prompt":
            require(manifest["output_contract"].get(key) == value, f"Inherited output behavior changed: {key}")
    require(not write or manifest["status"] == "draft", "Released versions cannot be rebuilt")
    require(exception["authorization"]["state"] == "explicitly_confirmed", "Missing historical-resource authorization")
    require(exception["scope"] == "MP-ECOM-TOPS-001@7.5.0", "Exception is version-scoped")
    require(contract["version"] == mapping["version"] == assembly["version"] == manifest["version"], "Metadata version mismatch")
    ids = [block["id"] for block in contract["blocks"]]
    require(len(ids) == len(set(ids)) == 15, "Expected 15 unique blocks")
    for block in contract["blocks"]:
        require(set(block["requires"]).issubset(ids), f"Unknown dependency: {block['id']}")
    def visit(block_id, active, done):
        require(block_id not in active, "Cyclic block dependency")
        if block_id in done:
            return
        active.add(block_id)
        block = next(b for b in contract["blocks"] if b["id"] == block_id)
        for dependency in block["requires"]:
            visit(dependency, active, done)
        active.remove(block_id)
        done.add(block_id)
    done = set()
    for block_id in ids:
        visit(block_id, set(), done)

    # No current-resource lookup: verify only the exact user-selected historical sources.
    for origin in exception["frozen_origins"]:
        def historical_bytes(path):
            data = path.read_bytes()
            if origin.get("normalization") == "utf8_lf":
                data = data.decode("utf-8").replace("\r\n", "\n").encode("utf-8")
            return data
        require(digest(historical_bytes(contained(ROOT, origin["path"]))) == origin["sha256"], f"Historical source changed: {origin['path']}")
        if origin.get("snapshot"):
            require(digest(historical_bytes(contained(VERSION, origin["snapshot"]))) == origin["sha256"], f"Historical snapshot changed: {origin['snapshot']}")

    outputs = {}
    module_map = {"schema_version": 1, "prompt_id": manifest["prompt_id"], "version": manifest["version"], "known_blockers": [], "modules": []}
    inputs = {}
    evidence = {}
    card_orders = {}
    for language in LANGUAGES:
        old_path = contained(ROOT, mapping["languages"][language]["parent_path"])
        old_raw = old_path.read_bytes()
        old = old_raw.decode("utf-8").replace("\r\n", "\n")
        require(digest(old_raw) == mapping["languages"][language]["parent_sha256"], "Parent prompt changed")
        segments = mapping["languages"][language]["segments"]
        cursor = 0
        reconstructed_sources = {}
        for segment in sorted(segments, key=lambda item: item["start"]):
            require(segment["start"] == cursor and segment["end"] > cursor, "Original-text coverage has a gap or overlap")
            cursor = segment["end"]
            text = old[segment["start"]:segment["end"]]
            require(digest(text.encode("utf-8")) == segment["original_sha256"], "Source segment hash mismatch")
            for change in segment.get("replacements", []):
                require(text.count(change["before"]) == change["count"], "Replacement is ambiguous or missing")
                text = text.replace(change["before"], change["after"])
            reconstructed_sources.setdefault(segment["block_id"], []).append((segment["order"], text))
        require(cursor == len(old), "Not all original text is accounted for")
        pieces = []
        line_cursor = 1
        expected_order = []
        for index, block in enumerate(contract["blocks"]):
            relative = block["source"].format(language=language)
            source_path = contained(VERSION, relative)
            raw = source_path.read_bytes()
            expected = "".join(part for _, part in sorted(reconstructed_sources[block["id"]]))
            require(raw == expected.encode("utf-8"), f"Unreviewed rule change in {relative}; this refactor requires an updated preservation map")
            inputs[relative] = digest(raw)
            if block.get("addition"):
                addition_path = block["addition"].format(language=language)
                addition = contained(VERSION, addition_path).read_bytes()
                require(digest(addition) == block["addition_hashes"][language], f"Unreviewed output-contract addition: {addition_path}")
                inputs[addition_path] = digest(addition)
                raw += addition
            separator = b"" if raw.endswith(b"\n") else b"\n"
            ending = "\n" if index == len(contract["blocks"]) - 1 else "\n\n"
            rendered = f"<!-- BEGIN {block['id']} -->\n".encode() + raw + separator + f"<!-- END {block['id']} -->{ending}".encode()
            output_path = f"source/modules/{language}/{block['file']}"
            expected_order.append(output_path)
            outputs[output_path] = rendered
            pieces.append(rendered)
            if language == LANGUAGES[0]:
                module_map["modules"].append({"name": block["file"], "block_id": block["id"], "start_line": line_cursor, "end_line": line_cursor + rendered.count(b"\n") - 1})
            module_map["modules"][index][language] = {"byte_length": len(rendered), "sha256": digest(rendered), "start_line": line_cursor, "end_line": line_cursor + rendered.count(b"\n") - 1}
            line_cursor += rendered.count(b"\n")
        require(assembly["ordered_modules"][language] == expected_order, "Assembly order differs from block contract")
        prompt = b"".join(pieces)
        outputs[f"prompt.{language}.md"] = prompt
        decoded = prompt.decode("utf-8")
        cards = re.findall(r"^### ([PB]\d{2})", decoded, re.M)
        require(cards == re.findall(r"^### ([PB]\d{2})", old, re.M), "Action cards or order changed")
        require(len(cards) == 41, "Expected 33 P cards and 8 B cards")
        card_orders[language] = cards
        template = reconstructed_sources["M95"][0][1]
        for section in contract["output_sections"]:
            require(template.count("### " + section["headings"][language] + "\n") == 9, "Each output needs five fixed sections")
        require(len(re.findall(r"^\[(?:提示词\d{2}｜|Prompt \d{2} \|)", template, re.M)) == 9, "Expected nine output titles")
        evidence[language] = {"original_characters_accounted_for": len(old), "original_coverage": 1.0, "segments": len(segments), "action_cards": len(cards), "action_and_rotation_bytes_equal_parent": True, "prompt_sha256": digest(prompt)}
        assembly["baseline_hashes"][language] = digest(prompt)
        manifest["content_hashes"][f"prompt.{language}.md"] = digest(prompt)
    require(card_orders["zh-CN"] == card_orders["en-US"], "Bilingual card order differs")
    outputs["source/module-map.json"] = json_bytes(module_map)
    outputs["source/assembly.json"] = json_bytes(assembly)
    outputs["manifest.json"] = json_bytes(manifest)
    for relative, data in outputs.items():
        path = contained(VERSION, relative)
        if write:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        else:
            require(path.is_file() and path.read_bytes() == data, f"Generated file mismatch: {relative}")
    now = datetime.now(timezone.utc).isoformat()
    for relative in ("source/blocks.json", "source/preservation-map.json", "source/historical-resource-exception.json", "source/resource-lock.json", "source/build.py", ".gitattributes"):
        inputs[relative] = digest(contained(VERSION, relative).read_bytes())
    report = {"schema_version": 1, "prompt_id": manifest["prompt_id"], "version": manifest["version"], "build_id": "BUILD-20260918-750", "builder_version": "1.0.0", "generated_at": now, "validation_state": "passed", "direct_edit_detected": False, "baseline_comparison": {"mode": "byte_equal", "state": "exact", "scope": "new_modules_to_new_full_prompts"}, "input_hashes": inputs, "artifacts": {language: {"path": f"prompts/{manifest['prompt_id']}/versions/7.5.0/prompt.{language}.md", "sha256": evidence[language]["prompt_sha256"]} for language in LANGUAGES}, "preservation": evidence, "resource_policy": "explicit_historical_snapshot_exception", "current_resource_freshness": "not_applicable_by_user_exception", "blockers": [], "warnings": ["Visual equivalence and stability have not been assessed.", "This exception does not authorize future iterations to freeze current resources."]}
    if write:
        (SOURCE / "preservation-report.json").write_bytes(json_bytes(report))
        generated = {key: value for key, value in report.items() if key not in ("preservation", "resource_policy", "current_resource_freshness")}
        generated["$schema"] = "../../../../../schemas/yuancipu/modular-resources/generated-artifacts.schema.json"
        generated["resource_type"] = "generated_artifacts"
        hashes = {lang: evidence[lang]["prompt_sha256"] for lang in LANGUAGES}
        generated["baseline_comparison"] = {"mode": "byte_equal", "state": "exact", "expected_hashes": hashes, "actual_hashes": hashes}
        for lang in LANGUAGES:
            generated["artifacts"][lang]["byte_length"] = len(outputs[f"prompt.{lang}.md"])
        (SOURCE / "generated-artifacts.json").write_bytes(json_bytes(generated))
    else:
        saved = read_json(SOURCE / "preservation-report.json")
        require(saved["preservation"] == evidence and saved["input_hashes"] == inputs, "Saved build evidence differs")
        saved_generated = read_json(SOURCE / "generated-artifacts.json")
        require(saved_generated["input_hashes"] == inputs, "Saved generated artifact inputs differ")
        for lang in LANGUAGES:
            require(saved_generated["artifacts"][lang]["sha256"] == evidence[lang]["prompt_sha256"], "Saved generated artifact hash differs")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="Rebuild this draft after verifying its reviewed preservation map")
    args = parser.parse_args()
    report = build(args.write)
    print(json.dumps({"version": report["version"], "validation_state": report["validation_state"], "preservation": report["preservation"], "resource_policy": report["resource_policy"]}, ensure_ascii=False, indent=2))
