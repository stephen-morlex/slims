export type Consultation = {
    id: number;
    step: string;
    agenda: string;
    place: string;
    planned_on: string;
    notice_given_on: string;
    notice_methods: string;
    notice_text: string;
    notice_due_on: string;
    scheduled_by_name: string;
    held_on: string | null;
    chaired_by: string | null;
    minutes: string | null;
    recorded_by_name: string | null;
    closed_by_name: string | null;
    closed_at: string | null;
    women: number;
    men: number;
    signatories: number;
    objections: number;
    unanswered: number;
    status: 'notice_given' | 'held' | 'closed';
};

export type Attendance = { role: string; women: number; men: number };

export type Signatory = {
    id: number;
    name: string;
    role: string;
    gender: 'female' | 'male';
    mark: 'signature' | 'thumbprint';
    witnessed_by: string | null;
    recorded_by_name: string;
};

export type Objection = {
    id: number;
    objector_name: string;
    objector_gender: 'female' | 'male';
    grounds: string;
    raised_on: string;
    recorded_by_name: string;
    outcome: 'answered' | 'withdrawn' | 'upheld' | 'referred' | null;
    response: string | null;
    responded_by_name: string | null;
};

export const NOTICE_METHODS = ['board', 'radio', 'announcement', 'place_of_worship', 'letter', 'sms'] as const;
export const GENDERS = ['female', 'male'] as const;
export const MARKS = ['signature', 'thumbprint'] as const;
export const OUTCOMES = ['answered', 'withdrawn', 'upheld', 'referred'] as const;

/** A calendar date (YYYY-MM-DD) in the officer's language, without shifting it across time zones. */
export function formatDay(value: string, lang: string) {
    return new Intl.DateTimeFormat(lang, { dateStyle: 'medium', timeZone: 'UTC' }).format(
        new Date(`${value}T00:00:00Z`),
    );
}

export function today() {
    return new Date().toISOString().slice(0, 10);
}
