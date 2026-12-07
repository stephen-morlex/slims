import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { NATIONALITY_TYPES, PARTY_TYPES, type PartyType } from '@/components/parties/standing';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useI18n } from '@/lib/i18n';

const UNSTATED = 'unstated';

/** The new-party form; loaded after the page has painted. */
export default function PartyForm() {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, transform } = useForm({
        party_type: 'person' as PartyType,
        name: '',
        gender: UNSTATED,
        nationality: 'SS',
        national_id: '',
        registration_number: '',
    });
    const isPerson = data.party_type === 'person';
    const hasNationality = NATIONALITY_TYPES.includes(data.party_type);

    function submit(event: FormEvent) {
        event.preventDefault();
        // Fields that do not apply to this kind of party are left out, not sent blank.
        transform((values) => {
            const fields: Record<string, string> = { party_type: values.party_type, name: values.name };
            if (isPerson && values.gender !== UNSTATED) {
                fields.gender = values.gender;
            }
            if (hasNationality) {
                fields.nationality = values.nationality;
            }
            const number = isPerson ? values.national_id : values.registration_number;
            if (number.trim()) {
                fields[isPerson ? 'national_id' : 'registration_number'] = number;
            }
            return fields;
        });
        post('/parties');
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
                <Label htmlFor="party_type">{t('party.type')}</Label>
                <Select
                    value={data.party_type}
                    onValueChange={(value) => value && setData('party_type', value as PartyType)}
                >
                    <SelectTrigger id="party_type" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {PARTY_TYPES.map((type) => (
                            <SelectItem key={type} value={type}>
                                {t(`party.types.${type}`)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError message={errors.party_type} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="name">{t('party.name')}</Label>
                <Input id="name" value={data.name} onChange={(event) => setData('name', event.target.value)} required />
                <FieldError message={errors.name} />
            </div>

            {hasNationality && (
                <div className="space-y-2">
                    <Label htmlFor="nationality">
                        {t(isPerson ? 'party.nationality' : 'party.registration_country')}
                    </Label>
                    <Input
                        id="nationality"
                        dir="ltr"
                        maxLength={2}
                        className="uppercase"
                        value={data.nationality}
                        onChange={(event) => setData('nationality', event.target.value)}
                        required
                    />
                    <p className="text-xs text-muted-foreground">{t('party.nationality_hint')}</p>
                    <FieldError message={errors.nationality} />
                </div>
            )}

            {isPerson ? (
                <>
                    <div className="space-y-2">
                        <Label htmlFor="gender">{t('party.gender')}</Label>
                        <Select value={data.gender} onValueChange={(value) => value && setData('gender', value)}>
                            <SelectTrigger id="gender" className="w-full">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {[UNSTATED, 'female', 'male'].map((gender) => (
                                    <SelectItem key={gender} value={gender}>
                                        {t(`party.genders.${gender}`)}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                        <p className="text-xs text-muted-foreground">{t('party.gender_hint')}</p>
                        <FieldError message={errors.gender} />
                    </div>
                    <div className="space-y-2 sm:col-span-2">
                        <Label htmlFor="national_id">{t('party.national_id')}</Label>
                        <Input
                            id="national_id"
                            dir="ltr"
                            value={data.national_id}
                            onChange={(event) => setData('national_id', event.target.value)}
                        />
                        <p className="text-xs text-muted-foreground">{t('party.national_id_hint')}</p>
                        <FieldError message={errors.national_id} />
                    </div>
                </>
            ) : (
                <div className="space-y-2">
                    <Label htmlFor="registration_number">{t('party.registration_number')}</Label>
                    <Input
                        id="registration_number"
                        dir="ltr"
                        value={data.registration_number}
                        onChange={(event) => setData('registration_number', event.target.value)}
                    />
                    <FieldError message={errors.registration_number} />
                </div>
            )}

            <div className="sm:col-span-2">
                <Button type="submit" disabled={processing}>
                    {t('party.save')}
                </Button>
            </div>
        </form>
    );
}
