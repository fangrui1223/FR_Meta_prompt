export type ExperimentLanguage = "zh-CN" | "en-US";
export type ExperimentDraft = Record<ExperimentLanguage, string>;
export type ExperimentRules = Record<ExperimentLanguage, Record<string, string>>;
export type ExperimentRating = null | "C" | "B" | "A" | "S" | "SS" | "SSS";
export type ExperimentImage = {
  id: string; path: string; originalName: string; sha256: string; width: number; height: number;
  role?: string | null; shot?: string | null;
};
export type ExperimentRevision = {
  id: string; createdAt: string; draft: ExperimentDraft; resourceBound: boolean;
  ruleSources: ExperimentRules | null; resourceFingerprint?: string | null;
  resourceRecipe?: unknown; resourceSnapshot?: unknown; reason: string;
};
export type ExperimentReferenceGroup = { id: string; title: string; images: ExperimentImage[] };
export type ExperimentBatch = {
  id: string; title: string; revisionId: string; referenceGroupId: string | null; createdAt: string;
  images: ExperimentImage[]; platform?: string; model?: string; executedPrompt?: string;
};
export type ExperimentIteration = {
  reason: string; actualChanges: string[]; confirmedImprovements: string[]; remainingIssues: string[];
};
export type ExperimentArchive = {
  status: "none" | "pending" | "complete"; id?: string; path?: string; commit?: string;
  error?: string | null; primaryReference?: string;
  supersededBy?: string | null; resolution?: "forked" | null;
};
export type Experiment = {
  schemaVersion: 1; id: string; promptId: string; baseVersion: string; title: string;
  status: "active" | "ended" | "retained"; revision: number; currentRevisionId: string;
  activeReferenceGroupId: string | null; createdAt: string; updatedAt: string;
  revisions: ExperimentRevision[]; referenceGroups: ExperimentReferenceGroup[]; batches: ExperimentBatch[];
  rating: ExperimentRating; feedback: string; iterationRecord: ExperimentIteration;
  messages: Array<{ id: string; role: "user" | "assistant"; content: string; createdAt: string }>;
  archive: ExperimentArchive; activeJobId?: string | null; pendingCandidateId?: string | null;
};
export type ExperimentRole = { id: string; label: string };
export type ExperimentImportSource = { path: string; name?: string; bytes?: number } | { name: string; dataUrl: string; bytes?: number };
export type ExperimentImportResult = { experiment: Experiment; accepted: string[]; rejected: Array<{ name: string; error: string }> };
export type ExperimentJob = {
  jobId: string; kind: "discussion" | "candidate"; status: "running" | "complete" | "failed" | "cancelled";
  progress: string; context: { revisionId: string; imageIds: string[]; imageCount: number };
  error?: string; message?: string; candidateId?: string; experimentRevision?: number;
};
export type ExperimentCandidate = {
  id: string; kind: "candidate"; experimentId: string; confirmedDirection: string; inputFingerprint: string;
  baseRevisionId: string; draft: ExperimentDraft; ruleSources: ExperimentRules | null;
  summary: string; actualChanges: string[]; remainingIssues: string[]; createdAt: string; status: string;
};
export type ExperimentOverviewItem = { id: string; title: string; status: string; path: string; fileCount: number; actions: string[] };
export type ExperimentOverview = {
  experiments: Experiment[]; pendingRuns: ExperimentOverviewItem[];
  technicalChanges: ExperimentOverviewItem[]; otherChanges: ExperimentOverviewItem[];
};

export const experimentGrades: Exclude<ExperimentRating, null>[] = ["C", "B", "A", "S", "SS", "SSS"];
export const emptyIteration = (): ExperimentIteration => ({ reason: "", actualChanges: [], confirmedImprovements: [], remainingIssues: [] });
export function currentExperimentRevision(experiment: Experiment) {
  return experiment.revisions.find((revision) => revision.id === experiment.currentRevisionId) ?? experiment.revisions[experiment.revisions.length - 1];
}
export function experimentWritable(experiment: Experiment) {
  return experiment.status === "active" && experiment.archive.status === "none";
}
