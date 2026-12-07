export type CaseTypeStep = { position: number; step: string; roles: string[]; deadline_days: number; guards: string[] };

export type CaseType = {
    code: string;
    version: number;
    name_en: string;
    name_ar: string;
    officers: string[];
    approvers: string[];
    steps: CaseTypeStep[];
};

export type Case = {
    id: string;
    number: string;
    case_type: string;
    jurisdiction_path: string;
    parcel_id: string | null;
    applicant_ref: string | null;
    summary: string;
    status: 'open' | 'closed';
    current_step: string;
    assignee_id: number | null;
    assignee_name: string | null;
    due_at: string;
    overdue: boolean;
    rule_set_version: number;
    opened_by_name: string;
    opened_at: string;
    proposed_outcome: 'granted' | 'refused' | null;
    decision_id: string | null;
    proposed_by: number | null;
    proposed_by_name: string | null;
    proposal_reasons: string | null;
    decision: 'granted' | 'refused' | null;
    decided_by_name: string | null;
    decided_at: string | null;
    reasons: string | null;
    decision_rule_set_version: number | null;
};

export function formatDate(value: string, lang: string) {
    return new Intl.DateTimeFormat(lang, { dateStyle: 'medium' }).format(new Date(value));
}
