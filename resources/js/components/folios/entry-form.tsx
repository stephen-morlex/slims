import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useI18n } from '@/lib/i18n';

export const ENTRY_TYPES = [
    'customary_ownership',
    'freehold',
    'lease',
    'sublease',
    'usufruct',
    'easement',
    'mortgage',
    'caveat',
    'court_order',
];

/** Registers a right or encumbrance on a parcel's folio; loaded only for registrars. */
export default function EntryForm({ parcelId }: { parcelId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({
        right_type: 'customary_ownership',
        party: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/parcels/${parcelId}/rights`, { preserveScroll: true, onSuccess: () => reset('party') });
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-3">
            <div className="space-y-2">
                <Label htmlFor="right_type">{t('folio.right_type')}</Label>
                <Select value={data.right_type} onValueChange={(value) => value && setData('right_type', value)}>
                    <SelectTrigger id="right_type" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {ENTRY_TYPES.map((type) => (
                            <SelectItem key={type} value={type}>
                                {t(`folio.types.${type}`)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError message={errors.right_type} />
            </div>
            <div className="space-y-2 sm:col-span-2">
                <Label htmlFor="party">{t('folio.party')}</Label>
                <Input
                    id="party"
                    dir="ltr"
                    value={data.party}
                    onChange={(event) => setData('party', event.target.value)}
                    required
                />
                <FieldError message={errors.party} />
            </div>
            <div className="sm:col-span-3">
                <Button type="submit" disabled={processing}>
                    {t('folio.submit')}
                </Button>
            </div>
        </form>
    );
}
