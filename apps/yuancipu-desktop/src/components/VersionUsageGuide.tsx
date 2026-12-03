import { useEffect, useState } from "react";
import { Button } from "@fluentui/react-components";
import { CopyRegular, EditRegular } from "@fluentui/react-icons";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import type { VersionIndex } from "../App";

export type UsageGuide = { reference_order: string; instructions: string };

export function VersionUsageGuide({ version, isTauri, onEdit }: {
  version: VersionIndex;
  isTauri: boolean;
  onEdit?: () => void;
}) {
  const [feedback, setFeedback] = useState<string | null>(null);
  useEffect(() => setFeedback(null), [version.version, version.usageGuide]);
  const guide = version.usageGuide;
  async function copy() {
    if (!guide) return;
    try {
      const text = [guide.reference_order, guide.instructions].filter(Boolean).join("\n\n");
      if (isTauri) await writeText(text);
      else await navigator.clipboard.writeText(text);
      setFeedback("已复制使用说明");
    } catch { setFeedback("复制失败，请重试"); }
  }
  return <section className="version-usage-guide" aria-label="参考图顺序与使用方式">
    <header><h3>参考图顺序与使用方式</h3><span>{!guide ? "待补充" : version.usageGuideSource === "contract" ? "自动识别，请核对" : "已记录，可修改"}</span></header>
    {guide ? <>
      <div className="usage-reference-order">{guide.reference_order}</div>
      {guide.instructions && <p className="usage-instructions">{guide.instructions}</p>}
    </> : <p className="usage-pending">本版尚未明确图序或包含需要确认的特殊流程，请在管理信息中补充使用说明。</p>}
    <footer>{guide && <Button size="small" appearance="subtle" icon={<CopyRegular />} aria-label="复制使用说明" onClick={copy}>复制使用说明</Button>}{onEdit && <Button size="small" appearance="subtle" icon={<EditRegular />} aria-label={guide ? "编辑使用说明" : "补充使用说明"} onClick={onEdit}>{guide ? "编辑使用说明" : "补充使用说明"}</Button>}<span role="status">{feedback}</span></footer>
  </section>;
}
