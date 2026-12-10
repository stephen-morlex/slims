import { useForm } from '@inertiajs/react';
import type { FormEvent, ReactNode } from 'react';

import {
    GENDERS,
    MARKS,
    NOTICE_METHODS,
    OUTCOMES,
    today,
    type Attendance,
    type Consultation,
    type Objection,
} from '@/components/consultations/types';
import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

function Field({ id, label, error, children }: { id: string; label: string; error?: string; children: ReactNode }) {
    return (
        <div className="space-y-2">
            <Label htmlFor={id}>{label}</Label>
            {children}
            <FieldError message={error} />
        </div>
    );
}

function Choice({
    id,
    value,
    options,
    prefix,
    onChange,
}: {
    id: string;
    value: string;
    options: readonly string[];
    prefix: string;
    onChange: (value: string) => void;
}) {
    const { t } = useI18n();

    return (
        <NativeSelect
            id={id}
            value={value}
            onChange={(event) => onChange(event.target.value)}
            wrapperClassName="w-full"
        >
            {options.map((option) => (
                <NativeSelectOption key={option} value={option}>
                    {t(`${prefix}.${option}`)}
                </NativeSelectOption>
            ))}
        </NativeSelect>
    );
}

/** Records the notice that calls a consultation; the meeting date must leave the notice period. */
export function ScheduleForm({ number }: { number: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({
        agenda: '',
        place: '',
        notice_given_on: today(),
        planned_on: '',
        notice_methods: ['board'] as string[],
        notice_text: '',
    });

    function toggle(method: string, checked: boolean) {
        setData(
            'notice_methods',
            checked ? [...data.notice_methods, method] : data.notice_methods.filter((known) => known !== method),
        );
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/consultations`);
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <div>
                <h3 className="text-sm font-medium">{t('consultations.schedule')}</h3>
                <p className="text-sm text-muted-foreground">{t('consultations.schedule_hint')}</p>
            </div>
            <Field id="agenda" label={t('consultations.agenda')} error={errors.agenda}>
                <Textarea
                    id="agenda"
                    rows={2}
                    value={data.agenda}
                    onChange={(e) => setData('agenda', e.target.value)}
                />
            </Field>
            <div className="grid gap-3 md:grid-cols-3">
                <Field id="place" label={t('consultations.place')} error={errors.place}>
                    <Input id="place" value={data.place} onChange={(e) => setData('place', e.target.value)} />
                </Field>
                <Field id="notice_given_on" label={t('consultations.notice_given_on')} error={errors.notice_given_on}>
                    <Input
                        id="notice_given_on"
                        type="date"
                        dir="ltr"
                        max={today()}
                        value={data.notice_given_on}
                        onChange={(e) => setData('notice_given_on', e.target.value)}
                    />
                </Field>
                <Field id="planned_on" label={t('consultations.planned_on')} error={errors.planned_on}>
                    <Input
                        id="planned_on"
                        type="date"
                        dir="ltr"
                        value={data.planned_on}
                        onChange={(e) => setData('planned_on', e.target.value)}
                    />
                </Field>
            </div>
            <fieldset className="space-y-2">
                <legend className="text-sm font-medium">{t('consultations.notice_methods')}</legend>
                <div className="flex flex-wrap gap-x-4 gap-y-2">
                    {NOTICE_METHODS.map((method) => (
                        <label key={method} className="flex items-center gap-2 text-sm">
                            <Checkbox
                                checked={data.notice_methods.includes(method)}
                                onCheckedChange={(checked) => toggle(method, !!checked)}
                            />
                            {t(`consultations.methods.${method}`)}
                        </label>
                    ))}
                </div>
                <FieldError message={errors.notice_methods} />
            </fieldset>
            <Field id="notice_text" label={t('consultations.notice_text')} error={errors.notice_text}>
                <Textarea
                    id="notice_text"
                    rows={3}
                    value={data.notice_text}
                    onChange={(e) => setData('notice_text', e.target.value)}
                />
            </Field>
            <Button type="submit" disabled={processing}>
                {t('consultations.schedule_submit')}
            </Button>
        </form>
    );
}

/** Records the meeting with attendance by role, women and men counted apart. */
export function MeetingForm({
    number,
    consultation,
    attendance,
    roles,
}: {
    number: string;
    consultation: Consultation;
    attendance: Attendance[];
    roles: string[];
}) {
    const { t } = useI18n();
    const { data, setData, patch, processing, errors } = useForm({
        held_on: consultation.held_on ?? consultation.notice_due_on,
        chaired_by: consultation.chaired_by ?? '',
        minutes: consultation.minutes ?? '',
        attendance: attendance.length > 0 ? attendance : [{ role: 'community_member', women: 0, men: 0 }],
    });
    const fieldErrors = errors as Record<string, string | undefined>;
    const unused = roles.filter((role) => !data.attendance.some((row) => row.role === role));

    function change(index: number, row: Partial<Attendance>) {
        setData(
            'attendance',
            data.attendance.map((current, position) => (position === index ? { ...current, ...row } : current)),
        );
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        patch(`/cases/${number}/consultations/${consultation.id}`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <p className="text-sm text-muted-foreground">{t('consultations.meeting_hint')}</p>
            <div className="grid gap-3 md:grid-cols-2">
                <Field id="held_on" label={t('consultations.held_on')} error={errors.held_on}>
                    <Input
                        id="held_on"
                        type="date"
                        dir="ltr"
                        min={consultation.notice_due_on}
                        max={today()}
                        value={data.held_on}
                        onChange={(e) => setData('held_on', e.target.value)}
                    />
                </Field>
                <Field id="chaired_by" label={t('consultations.chaired_by')} error={errors.chaired_by}>
                    <Input
                        id="chaired_by"
                        value={data.chaired_by}
                        onChange={(e) => setData('chaired_by', e.target.value)}
                    />
                </Field>
            </div>
            <fieldset className="space-y-2">
                <legend className="text-sm font-medium">{t('consultations.attendance')}</legend>
                {data.attendance.map((row, index) => (
                    <div key={index} className="grid grid-cols-[1fr_6rem_6rem_auto] items-end gap-2">
                        <Field
                            id={`role_${index}`}
                            label={t('consultations.role')}
                            error={fieldErrors[`attendance.${index}.role`]}
                        >
                            <Choice
                                id={`role_${index}`}
                                value={row.role}
                                options={[row.role, ...unused]}
                                prefix="consultations.roles"
                                onChange={(role) => change(index, { role })}
                            />
                        </Field>
                        <Field
                            id={`women_${index}`}
                            label={t('consultations.women')}
                            error={fieldErrors[`attendance.${index}.women`]}
                        >
                            <Input
                                id={`women_${index}`}
                                type="number"
                                min={0}
                                dir="ltr"
                                value={String(row.women)}
                                onChange={(e) => change(index, { women: Number(e.target.value) })}
                            />
                        </Field>
                        <Field
                            id={`men_${index}`}
                            label={t('consultations.men')}
                            error={fieldErrors[`attendance.${index}.men`]}
                        >
                            <Input
                                id={`men_${index}`}
                                type="number"
                                min={0}
                                dir="ltr"
                                value={String(row.men)}
                                onChange={(e) => change(index, { men: Number(e.target.value) })}
                            />
                        </Field>
                        <Button
                            type="button"
                            variant="ghost"
                            disabled={data.attendance.length === 1}
                            onClick={() =>
                                setData(
                                    'attendance',
                                    data.attendance.filter((_, position) => position !== index),
                                )
                            }
                        >
                            {t('consultations.remove_row')}
                        </Button>
                    </div>
                ))}
                {unused.length > 0 && (
                    <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        onClick={() =>
                            setData('attendance', [...data.attendance, { role: unused[0], women: 0, men: 0 }])
                        }
                    >
                        {t('consultations.add_row')}
                    </Button>
                )}
                <FieldError message={errors.attendance} />
            </fieldset>
            <Field id="minutes" label={t('consultations.minutes')} error={errors.minutes}>
                <Textarea
                    id="minutes"
                    rows={6}
                    value={data.minutes}
                    onChange={(e) => setData('minutes', e.target.value)}
                />
            </Field>
            <Button type="submit" disabled={processing}>
                {t('consultations.record')}
            </Button>
        </form>
    );
}

export function SignatoryForm({
    number,
    consultationId,
    roles,
}: {
    number: string;
    consultationId: number;
    roles: string[];
}) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({
        name: '',
        role: roles[0] ?? 'community_member',
        gender: 'female',
        mark: 'signature',
        witnessed_by: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/consultations/${consultationId}/signatories`, {
            preserveScroll: true,
            onSuccess: () => reset('name', 'witnessed_by'),
        });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <div className="grid gap-3 md:grid-cols-2">
                <Field id="signatory_name" label={t('consultations.name')} error={errors.name}>
                    <Input id="signatory_name" value={data.name} onChange={(e) => setData('name', e.target.value)} />
                </Field>
                <Field id="signatory_role" label={t('consultations.role')} error={errors.role}>
                    <Choice
                        id="signatory_role"
                        value={data.role}
                        options={roles}
                        prefix="consultations.roles"
                        onChange={(v) => setData('role', v)}
                    />
                </Field>
                <Field id="signatory_gender" label={t('consultations.gender')} error={errors.gender}>
                    <Choice
                        id="signatory_gender"
                        value={data.gender}
                        options={GENDERS}
                        prefix="consultations.genders"
                        onChange={(v) => setData('gender', v)}
                    />
                </Field>
                <Field id="signatory_mark" label={t('consultations.mark')} error={errors.mark}>
                    <Choice
                        id="signatory_mark"
                        value={data.mark}
                        options={MARKS}
                        prefix="consultations.marks"
                        onChange={(v) => setData('mark', v)}
                    />
                </Field>
            </div>
            {data.mark === 'thumbprint' && (
                <Field id="witnessed_by" label={t('consultations.witnessed_by')} error={errors.witnessed_by}>
                    <Input
                        id="witnessed_by"
                        value={data.witnessed_by}
                        onChange={(e) => setData('witnessed_by', e.target.value)}
                    />
                    <p className="text-xs text-muted-foreground">{t('consultations.witness_hint')}</p>
                </Field>
            )}
            <Button type="submit" variant="outline" disabled={processing}>
                {t('consultations.add_signatory')}
            </Button>
        </form>
    );
}

export function ObjectionForm({ number, consultationId }: { number: string; consultationId: number }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({
        objector_name: '',
        objector_gender: 'female',
        grounds: '',
        raised_on: today(),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/consultations/${consultationId}/objections`, {
            preserveScroll: true,
            onSuccess: () => reset('objector_name', 'grounds'),
        });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <h3 className="text-sm font-medium">{t('consultations.raise')}</h3>
            <div className="grid gap-3 md:grid-cols-3">
                <Field id="objector_name" label={t('consultations.objector')} error={errors.objector_name}>
                    <Input
                        id="objector_name"
                        value={data.objector_name}
                        onChange={(e) => setData('objector_name', e.target.value)}
                    />
                </Field>
                <Field id="objector_gender" label={t('consultations.gender')} error={errors.objector_gender}>
                    <Choice
                        id="objector_gender"
                        value={data.objector_gender}
                        options={GENDERS}
                        prefix="consultations.genders"
                        onChange={(v) => setData('objector_gender', v)}
                    />
                </Field>
                <Field id="raised_on" label={t('consultations.raised_on')} error={errors.raised_on}>
                    <Input
                        id="raised_on"
                        type="date"
                        dir="ltr"
                        max={today()}
                        value={data.raised_on}
                        onChange={(e) => setData('raised_on', e.target.value)}
                    />
                </Field>
            </div>
            <Field id="grounds" label={t('consultations.grounds')} error={errors.grounds}>
                <Textarea
                    id="grounds"
                    rows={2}
                    value={data.grounds}
                    onChange={(e) => setData('grounds', e.target.value)}
                />
            </Field>
            <Button type="submit" variant="outline" disabled={processing}>
                {t('consultations.raise')}
            </Button>
        </form>
    );
}

export function ResponseForm({
    number,
    consultationId,
    objection,
}: {
    number: string;
    consultationId: number;
    objection: Objection;
}) {
    const { t } = useI18n();
    const { data, setData, patch, processing, errors } = useForm({ outcome: 'answered', response: '' });
    const id = `response_${objection.id}`;

    function submit(event: FormEvent) {
        event.preventDefault();
        patch(`/cases/${number}/consultations/${consultationId}/objections/${objection.id}`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="mt-2 space-y-2">
            <div className="grid gap-2 md:grid-cols-[10rem_1fr]">
                <Choice
                    id={`${id}_outcome`}
                    value={data.outcome}
                    options={OUTCOMES}
                    prefix="consultations.outcomes"
                    onChange={(v) => setData('outcome', v)}
                />
                <Textarea
                    id={id}
                    rows={2}
                    aria-label={t('consultations.response')}
                    value={data.response}
                    onChange={(e) => setData('response', e.target.value)}
                />
            </div>
            <FieldError message={errors.response} />
            <Button type="submit" size="sm" variant="outline" disabled={processing}>
                {t('consultations.respond')}
            </Button>
        </form>
    );
}

export function CloseForm({ number, consultationId }: { number: string; consultationId: number }) {
    const { t } = useI18n();
    const { post, processing, errors } = useForm({});
    const fieldErrors = errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/consultations/${consultationId}/closure`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-2">
            <p className="text-sm text-muted-foreground">{t('consultations.close_hint')}</p>
            <FieldError message={fieldErrors.consultation} />
            <Button type="submit" disabled={processing}>
                {t('consultations.close')}
            </Button>
        </form>
    );
}
