import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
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

type LiveEntry = { id: string; priority: number; right_type: string; party_name: string | null; party_ref: string };

/** Which term fields each kind of entry takes (B4.5); the rules themselves live in `land-rules`. */
const FIELDS: Record<
    string,
    { term?: 'required' | 'optional' | 'expiry'; rent?: boolean; parents?: string[]; reason?: boolean }
> = {
    lease: { term: 'required', rent: true },
    sublease: { term: 'required', rent: true, parents: ['lease', 'usufruct'] },
    usufruct: { term: 'optional' },
    easement: { term: 'optional' },
    mortgage: { parents: ['customary_ownership', 'freehold', 'lease'] },
    caveat: { term: 'expiry', reason: true },
};

/** Registers a right or encumbrance with its terms on a parcel's folio; loaded only for registrars. */
export default function EntryForm({ parcelId, live = [] }: { parcelId: string; live?: LiveEntry[] }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({
        right_type: 'customary_ownership',
        party: '',
        starts_on: '',
        ends_on: '',
        annual_rent: '',
        parent_right_id: '',
        reason: '',
    });
    const fields = FIELDS[data.right_type] ?? {};
    const parents = live.filter((entry) => fields.parents?.includes(entry.right_type));

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/parcels/${parcelId}/rights`, { preserveScroll: true, onSuccess: () => reset() });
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
                <Label htmlFor="party">{data.right_type === 'mortgage' ? t('folio.lender') : t('folio.party')}</Label>
                <Input
                    id="party"
                    dir="ltr"
                    value={data.party}
                    onChange={(event) => setData('party', event.target.value)}
                    required
                />
                <FieldError message={errors.party} />
            </div>

            {fields.parents && (
                <div className="space-y-2 sm:col-span-3">
                    <Label htmlFor="parent_right_id">
                        {data.right_type === 'mortgage' ? t('folio.encumbered_right') : t('folio.head_right')}
                    </Label>
                    <Select
                        value={data.parent_right_id}
                        onValueChange={(value) => value && setData('parent_right_id', value)}
                    >
                        <SelectTrigger id="parent_right_id" className="w-full">
                            <SelectValue placeholder={t('folio.choose_right')} />
                        </SelectTrigger>
                        <SelectContent>
                            {parents.map((entry) => (
                                <SelectItem key={entry.id} value={entry.id}>
                                    {`${entry.priority}. ${t(`folio.types.${entry.right_type}`)} · ${entry.party_name ?? entry.party_ref}`}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    {parents.length === 0 && <p className="text-sm text-muted-foreground">{t('folio.no_parent')}</p>}
                </div>
            )}

            {fields.term && fields.term !== 'expiry' && (
                <div className="space-y-2">
                    <Label htmlFor="starts_on">{t('folio.starts_on')}</Label>
                    <Input
                        id="starts_on"
                        type="date"
                        value={data.starts_on}
                        onChange={(event) => setData('starts_on', event.target.value)}
                        required={fields.term === 'required' || data.right_type === 'usufruct'}
                    />
                    <FieldError message={errors.starts_on} />
                </div>
            )}
            {fields.term && (
                <div className="space-y-2">
                    <Label htmlFor="ends_on">
                        {fields.term === 'expiry' ? t('folio.expires_on') : t('folio.ends_on')}
                    </Label>
                    <Input
                        id="ends_on"
                        type="date"
                        value={data.ends_on}
                        onChange={(event) => setData('ends_on', event.target.value)}
                        required={fields.term === 'required'}
                    />
                    <FieldError message={errors.ends_on} />
                </div>
            )}
            {fields.rent && (
                <div className="space-y-2">
                    <Label htmlFor="annual_rent">{t('folio.annual_rent')}</Label>
                    <Input
                        id="annual_rent"
                        inputMode="decimal"
                        dir="ltr"
                        value={data.annual_rent}
                        onChange={(event) => setData('annual_rent', event.target.value)}
                    />
                    <FieldError message={errors.annual_rent} />
                </div>
            )}
            {fields.reason && (
                <div className="space-y-2 sm:col-span-3">
                    <Label htmlFor="reason">{t('folio.reason')}</Label>
                    <Textarea
                        id="reason"
                        value={data.reason}
                        onChange={(event) => setData('reason', event.target.value)}
                        required
                    />
                    <FieldError message={errors.reason} />
                </div>
            )}
            <p className="text-sm text-muted-foreground sm:col-span-3">{t(`folio.rules.${data.right_type}`)}</p>

            <div className="sm:col-span-3">
                <Button type="submit" disabled={processing}>
                    {t('folio.submit')}
                </Button>
            </div>
        </form>
    );
}
