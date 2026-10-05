"""Build/check the explicitly authorized 7.6.0 historical-action exception.

Edit bilingual source/rules and its reviewed preservation map, then run --write.
This version-local builder never reads current cards or changes registry pointers.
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
LANGUAGES = ('zh-CN', 'en-US')
ORDER = ['10-task-and-input.md', '19-optional-detail-references.md', '20-priority.md', '30-locks.md', '40-rotation-and-shot-duties.md', '50-action-selection-and-compatibility.md', '60-action-cards.md', '70-shot-camera-and-realism.md', '80-output-and-preflight.md', '99-user-detail-notes.md']

def digest(data):
    return 'sha256:' + hashlib.sha256(data).hexdigest()

def read_json(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))

def json_bytes(value):
    return (json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode('utf-8')

def contained(base, relative):
    path = (base / relative).resolve()
    require(not Path(relative).is_absolute() and path.is_relative_to(base.resolve()), f'Path outside package: {relative}')
    return path

def require(condition, message):
    if not condition:
        raise ValueError(message)

def build(write=False):
    manifest = read_json(VERSION / 'manifest.json')
    mapping = read_json(SOURCE / 'preservation-map.json')
    exception = read_json(SOURCE / 'historical-resource-exception.json')
    assembly = read_json(SOURCE / 'assembly.json')
    parent = read_json(VERSION.parent / '7.4.0/manifest.json')
    require(manifest['prompt_id'] == mapping['prompt_id'] == assembly['prompt_id'] == 'MP-ECOM-TOPS-001', 'Wrong prompt ID')
    require(manifest['version'] == mapping['version'] == assembly['version'] == exception['version'] == '7.6.0', 'Wrong version')
    require(manifest['parent_version'] == mapping['parent_version'] == '7.4.0', 'Wrong parent')
    require(not write or manifest['status'] == 'draft', 'Released versions cannot be rebuilt')
    require(exception['scope'] == 'MP-ECOM-TOPS-001@7.6.0' and exception['authorization']['state'] == 'explicitly_confirmed', 'Missing version-scoped user authorization')
    for key in ('controlled_action_contract', 'variation_rotation_contract', 'output_contract', 'consistency_contract', 'camera_contract', 'realism_contract', 'fixed_visual_master_contract'):
        require(manifest[key] == parent[key], f'Protected parent contract changed: {key}')
    require(manifest['input_contract']['reference_count'] == 5 and manifest['input_contract']['optional_detail_references']['start_index'] == 6, 'Lost 5+optional runtime contract')
    for origin in exception['frozen_origins']:
        for base, key in ((ROOT, 'path'), (VERSION, 'snapshot')):
            require(digest(contained(base, origin[key]).read_bytes()) == origin['sha256'], f'Historical source/snapshot changed: {origin[key]}')
    lock = read_json(SOURCE / 'resource-lock.json')
    require(lock['version'] == '7.6.0' and lock['prompt_id'] == manifest['prompt_id'], 'Resource lock identity mismatch')
    for key in ('action_set_references', 'action_card_references', 'source_assets'):
        require(lock[key] == read_json(SOURCE / 'provenance/7.4.0-resource-lock.json')[key], f'Historical dependency selection changed: {key}')

    outputs, inputs, evidence, orders = {}, {}, {}, {}
    module_map = {'schema_version': 1, 'prompt_id': manifest['prompt_id'], 'version': manifest['version'], 'known_blockers': [], 'modules': [{'name': name} for name in ORDER]}
    for language in LANGUAGES:
        entries = {entry['name']: entry for entry in mapping['languages'][language]}
        require(set(entries) == set(ORDER), 'Missing or duplicate modules')
        expected_order = [f'source/modules/{language}/{name}' for name in ORDER]
        require(assembly['ordered_modules'][language] == expected_order, 'Assembly order mismatch')
        pieces, line_cursor = [], 1
        for index, name in enumerate(ORDER):
            entry = entries[name]
            source_path = contained(VERSION, entry['source'])
            raw = source_path.read_bytes()
            inputs[entry['source']] = digest(raw)
            if 'parent_path' in entry:
                parent_raw = contained(ROOT, entry['parent_path']).read_bytes()
                require(digest(parent_raw) == entry['parent_sha256'], f'Parent module changed: {name}')
                expected = parent_raw.decode('utf-8').replace('\r\n', '\n')
                for operation in entry['operations']:
                    if 'append' in operation:
                        expected += operation['append']
                    else:
                        require(expected.count(operation['before']) == operation['count'], f'Replacement mismatch: {language}/{name}')
                        expected = expected.replace(operation['before'], operation['after'])
                require(raw == expected.encode() and digest(raw) == entry['result_sha256'], f'Unreviewed rule change: {entry["source"]}')
            else:
                require(digest(raw) == entry['addition_sha256'], f'Unreviewed added rule: {name}')
            require(raw.endswith(b'\n'), f'Module requires final newline: {name}')
            relative = expected_order[index]
            outputs[relative] = raw
            pieces.append(raw)
            module_map['modules'][index][language] = {'byte_length': len(raw), 'sha256': digest(raw), 'start_line': line_cursor, 'end_line': line_cursor + raw.count(b'\n') - 1}
            line_cursor += raw.count(b'\n')
        prompt = b''.join(pieces)
        outputs[f'prompt.{language}.md'] = prompt
        old = (VERSION.parent / f'7.4.0/prompt.{language}.md').read_text(encoding='utf-8')
        cards = re.findall(r'^### ([PB]\d{2})', prompt.decode(), re.M)
        require(cards == re.findall(r'^### ([PB]\d{2})', old, re.M) and len(cards) == 41, 'Action order changed')
        require(len(re.findall(r'^\[(?:提示词\d{2}｜|Prompt \d{2} \|)', prompt.decode(), re.M)) == 9, 'Expected nine output blocks')
        orders[language] = cards
        frozen_rotation = (SOURCE / f'frozen/{language}/40-rotation-and-shot-duties.md').read_text(encoding='utf-8')
        new_rotation = outputs[f'source/modules/{language}/40-rotation-and-shot-duties.md'].decode()
        ending = '## 五、' if language == 'zh-CN' else '## 5.'
        rotation_core = lambda body: body[body.index('### 4.1'):body.index(ending)]
        require(rotation_core(frozen_rotation) == rotation_core(new_rotation), 'Rotation pools/formulas/filters changed')
        evidence[language] = {'action_cards': len(cards), 'action_card_bytes_equal_parent': True, 'rotation_pools_formulas_and_filters_equal_parent': True, 'output_blocks': 9, 'prompt_sha256': digest(prompt)}
        manifest.setdefault('content_hashes', {})[f'prompt.{language}.md'] = digest(prompt)
        assembly['baseline_hashes'][language] = digest(prompt)
    require(orders['zh-CN'] == orders['en-US'], 'Bilingual action order differs')
    outputs['manifest.json'] = json_bytes(manifest)
    outputs['source/assembly.json'] = json_bytes(assembly)
    outputs['source/module-map.json'] = json_bytes(module_map)
    for relative, data in outputs.items():
        path = contained(VERSION, relative)
        if write:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        else:
            require(path.is_file() and path.read_bytes() == data, f'Generated file mismatch: {relative}')
    for relative in ('source/preservation-map.json', 'source/historical-resource-exception.json', 'source/resource-lock.json', 'source/build.py', '.gitattributes'):
        inputs[relative] = digest(contained(VERSION, relative).read_bytes())
    hashes = {lang: evidence[lang]['prompt_sha256'] for lang in LANGUAGES}
    report = {'$schema': '../../../../../schemas/yuancipu/modular-resources/generated-artifacts.schema.json', 'schema_version': 1, 'resource_type': 'generated_artifacts', 'prompt_id': manifest['prompt_id'], 'version': manifest['version'], 'build_id': 'BUILD-20261005-760', 'builder_version': '1.0.0', 'generated_at': datetime.now(timezone.utc).isoformat(), 'validation_state': 'passed', 'direct_edit_detected': False, 'baseline_comparison': {'mode': 'byte_equal', 'state': 'exact', 'expected_hashes': hashes, 'actual_hashes': hashes}, 'input_hashes': inputs, 'artifacts': {lang: {'path': f'prompts/{manifest["prompt_id"]}/versions/7.6.0/prompt.{lang}.md', 'sha256': hashes[lang], 'byte_length': len(outputs[f'prompt.{lang}.md'])} for lang in LANGUAGES}, 'blockers': [], 'warnings': ['Actual reasoning outputs, image quality and repeat-run stability have not been assessed.', 'Historical-resource exception is explicitly authorized only for this version.']}
    preservation = dict(report, preservation=evidence, resource_policy='explicit_historical_snapshot_exception', current_resource_freshness='not_applicable_by_explicit_user_exception')
    if write:
        (SOURCE / 'generated-artifacts.json').write_bytes(json_bytes(report))
        (SOURCE / 'preservation-report.json').write_bytes(json_bytes(preservation))
    else:
        for name in ('generated-artifacts.json', 'preservation-report.json'):
            saved = read_json(SOURCE / name)
            require(saved['input_hashes'] == inputs and saved['artifacts'] == report['artifacts'], f'Saved build evidence differs: {name}')
        require(read_json(SOURCE / 'preservation-report.json')['preservation'] == evidence, 'Preservation evidence differs')
    return preservation

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true')
    args = parser.parse_args()
    report = build(args.write)
    print(json.dumps({key: report[key] for key in ('version', 'validation_state', 'preservation', 'resource_policy')}, ensure_ascii=False, indent=2))
