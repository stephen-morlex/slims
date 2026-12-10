import { useForm } from '@inertiajs/react';
import type { FormEvent, ReactNode } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

type Candidate = { id: number; name: string };

function Field({ id, label, error, children }: { id: string; label: string; error?: string; children: ReactNode }) {
    return (
        <div className="space-y-2">
            <Label htmlFor={id}>{label}</Label>
            {children}
            <FieldError message={error} />
        </div>
    );
}

export function AssignForm({
    number,
    candidates,
    current,
}: {
    number: string;
    candidates: Candidate[];
    current: number | null;
}) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({
        assignee_id: String(current ?? candidates[0]?.id ?? ''),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/assignment`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="flex flex-wrap items-end gap-2">
            <Field id="assignee_id" label={t('cases.assign_to')} error={errors.assignee_id}>
                <Select value={data.assignee_id} onValueChange={(value) => value && setData('assignee_id', value)}>
                    <SelectTrigger id="assignee_id" className="w-64">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {candidates.map((candidate) => (
                            <SelectItem key={candidate.id} value={String(candidate.id)}>
                                {candidate.name}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Button type="submit" variant="outline" disabled={processing || candidates.length === 0}>
                {t('cases.assign')}
            </Button>
        </form>
    );
}

export function CompleteStepForm({ number }: { number: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({ note: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/steps`, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <Field id="note" label={t('cases.note')} error={errors.note}>
                <Textarea
                    id="note"
                    rows={2}
                    value={data.note}
                    onChange={(event) => setData('note', event.target.value)}
                    required
                />
            </Field>
            <Button type="submit" disabled={processing}>
                {t('cases.complete')}
            </Button>
        </form>
    );
}

export function ProposeForm({ number }: { number: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({ outcome: 'granted', reasons: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/decisions`, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <Field id="outcome" label={t('cases.decision')} error={errors.outcome}>
                <Select value={data.outcome} onValueChange={(value) => value && setData('outcome', value)}>
                    <SelectTrigger id="outcome" className="w-48">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {['granted', 'refused'].map((outcome) => (
                            <SelectItem key={outcome} value={outcome}>
                                {t(`cases.outcomes.${outcome}`)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Field id="proposal_reasons" label={t('cases.reasons')} error={errors.reasons}>
                <Textarea
                    id="proposal_reasons"
                    rows={3}
                    value={data.reasons}
                    onChange={(event) => setData('reasons', event.target.value)}
                    required
                />
            </Field>
            <Button type="submit" disabled={processing}>
                {t('cases.propose_submit')}
            </Button>
        </form>
    );
}

export function DecideForm({ decisionId }: { decisionId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ approve: true, reasons: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/decisions/${decisionId}/outcome`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <Field id="approve" label={t('cases.decide')}>
                <Select
                    value={data.approve ? 'confirm' : 'reject'}
                    onValueChange={(value) => value && setData('approve', value === 'confirm')}
                >
                    <SelectTrigger id="approve" className="w-48">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        <SelectItem value="confirm">{t('cases.confirm')}</SelectItem>
                        <SelectItem value="reject">{t('cases.reject')}</SelectItem>
                    </SelectContent>
                </Select>
            </Field>
            <Field id="decision_reasons" label={t('cases.reasons')} error={errors.reasons}>
                <Textarea
                    id="decision_reasons"
                    rows={3}
                    value={data.reasons}
                    onChange={(event) => setData('reasons', event.target.value)}
                    required
                />
            </Field>
            <Button type="submit" disabled={processing}>
                {t('cases.decide')}
            </Button>
        </form>
    );
}

export function DeclareForm({ number }: { number: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ reason: '', party_ref: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/conflict-declarations`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <Field id="declare_reason" label={t('cases.declare_reason')} error={errors.reason}>
                <Textarea
                    id="declare_reason"
                    rows={2}
                    value={data.reason}
                    onChange={(event) => setData('reason', event.target.value)}
                    required
                />
            </Field>
            <Button type="submit" variant="destructive" disabled={processing}>
                {t('cases.declare_submit')}
            </Button>
        </form>
    );
}
export * from '@/components/consultations/consultation-forms';
export { default as CaseConsultations } from '@/components/consultations/case-consultations';
