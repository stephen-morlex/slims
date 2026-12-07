import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { useI18n } from '@/lib/i18n';

/** The second approver's decision; loaded only for approvers, after the page has painted. */
export default function DecideForm({ decisionId }: { decisionId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ approve: true, reasons: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/decisions/${decisionId}/outcome`, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-4">
            <ToggleGroup
                value={[data.approve ? 'adopt' : 'reject']}
                deselectable={false}
                onValueChange={([value]) => value && setData('approve', value === 'adopt')}
                variant="outline"
            >
                <ToggleGroupItem value="adopt">{t('zoning.adopt')}</ToggleGroupItem>
                <ToggleGroupItem value="reject">{t('zoning.reject')}</ToggleGroupItem>
            </ToggleGroup>
            <div className="space-y-2">
                <Label htmlFor="reasons">{t('zoning.reasons')}</Label>
                <Textarea
                    id="reasons"
                    rows={3}
                    value={data.reasons}
                    onChange={(event) => setData('reasons', event.target.value)}
                    required
                />
                <FieldError message={errors.reasons} />
            </div>
            <Button type="submit" disabled={processing}>
                {t('zoning.record')}
            </Button>
        </form>
    );
}
