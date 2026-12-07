import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import type { Deadline, Period } from '@/components/cases/case-deadlines';
import { formatDate } from '@/components/cases/types';
import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

function today() {
    return new Date().toISOString().slice(0, 10);
}

export function StartDeadlineForm({ number, periods }: { number: string; periods: Period[] }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({
        period: periods[0]?.code ?? '',
        began_on: today(),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/cases/${number}/deadlines`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <div>
                <h3 className="text-sm font-medium">{t('deadlines.start')}</h3>
                <p className="text-sm text-muted-foreground">{t('deadlines.start_hint')}</p>
            </div>
            <div className="space-y-2">
                <Label htmlFor="period">{t('deadlines.period')}</Label>
                <Select value={data.period} onValueChange={(value) => value && setData('period', value)}>
                    <SelectTrigger id="period" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {periods.map((period) => (
                            <SelectItem key={period.code} value={period.code}>
                                {t(`deadlines.periods.${period.code}`)} ({t(`deadlines.kinds.${period.kind}`)})
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError message={errors.period} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="began_on">{t('deadlines.began_on')}</Label>
                <Input
                    id="began_on"
                    type="date"
                    dir="ltr"
                    max={today()}
                    value={data.began_on}
                    onChange={(event) => setData('began_on', event.target.value)}
                />
                <FieldError message={errors.began_on} />
            </div>
            <Button type="submit" disabled={processing}>
                {t('deadlines.submit')}
            </Button>
        </form>
    );
}

export function MeetDutyForm({ number, duties }: { number: string; duties: Deadline[] }) {
    const { t, locale } = useI18n();
    const { data, setData, patch, processing, errors, reset } = useForm({
        deadline: String(duties[0].id),
        note: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        patch(`/cases/${number}/deadlines/${data.deadline}`, {
            preserveScroll: true,
            onSuccess: () => reset('note'),
        });
    }

    return (
        <form onSubmit={submit} className="space-y-3">
            <h3 className="text-sm font-medium">{t('deadlines.meet')}</h3>
            <div className="space-y-2">
                <Label htmlFor="deadline">{t('deadlines.period')}</Label>
                <Select value={data.deadline} onValueChange={(value) => value && setData('deadline', value)}>
                    <SelectTrigger id="deadline" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {duties.map((duty) => (
                            <SelectItem key={duty.id} value={String(duty.id)}>
                                {t(`deadlines.periods.${duty.period}`)}, {formatDate(duty.due_at, locale.lang)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </div>
            <div className="space-y-2">
                <Label htmlFor="met_note">{t('deadlines.met_note')}</Label>
                <Textarea
                    id="met_note"
                    rows={2}
                    value={data.note}
                    onChange={(event) => setData('note', event.target.value)}
                />
                <FieldError message={errors.note} />
            </div>
            <Button type="submit" variant="outline" disabled={processing}>
                {t('deadlines.meet')}
            </Button>
        </form>
    );
}
