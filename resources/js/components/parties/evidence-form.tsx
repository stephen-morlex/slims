import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useI18n } from '@/lib/i18n';

const PERSON_KINDS = ['national_id', 'passport', 'witness_statement'];
const BODY_KINDS = ['registration_certificate'];

/** An ID, passport, certificate or witness statement for a party; loaded only for officers who record evidence. */
export default function EvidenceForm({ partyId, isPerson }: { partyId: string; isPerson: boolean }) {
    const { t } = useI18n();
    const kinds = isPerson ? PERSON_KINDS : BODY_KINDS;
    const { data, setData, post, processing, errors, progress, reset, transform } = useForm<{
        kind: string;
        reference: string;
        witness_name: string;
        file: File | null;
    }>({ kind: kinds[0], reference: '', witness_name: '', file: null });
    const isWitness = data.kind === 'witness_statement';

    function submit(event: FormEvent) {
        event.preventDefault();
        transform((values) => {
            const fields: Record<string, string | File> = { kind: values.kind };
            if (isWitness) {
                fields.witness_name = values.witness_name;
            } else {
                fields.reference = values.reference;
            }
            if (values.file) {
                fields.file = values.file;
            }
            return fields;
        });
        post(`/parties/${partyId}/identity-evidence`, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => reset(),
        });
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
                <Label htmlFor="kind">{t('party.kind')}</Label>
                <Select value={data.kind} onValueChange={(value) => value && setData('kind', value)}>
                    <SelectTrigger id="kind" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {kinds.map((kind) => (
                            <SelectItem key={kind} value={kind}>
                                {t(`party.kinds.${kind}`)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError message={errors.kind} />
            </div>
            {isWitness ? (
                <div className="space-y-2">
                    <Label htmlFor="witness_name">{t('party.witness_name')}</Label>
                    <Input
                        id="witness_name"
                        value={data.witness_name}
                        onChange={(event) => setData('witness_name', event.target.value)}
                        required
                    />
                    <FieldError message={errors.witness_name} />
                </div>
            ) : (
                <div className="space-y-2">
                    <Label htmlFor="reference">{t('party.reference')}</Label>
                    <Input
                        id="reference"
                        dir="ltr"
                        value={data.reference}
                        onChange={(event) => setData('reference', event.target.value)}
                        required
                    />
                    <FieldError message={errors.reference} />
                </div>
            )}
            <div className="space-y-2 sm:col-span-2">
                <Label htmlFor="file">{t('party.file')}</Label>
                <Input
                    id="file"
                    type="file"
                    accept="application/pdf,image/jpeg,image/png,audio/*"
                    onChange={(event) => setData('file', event.target.files?.[0] ?? null)}
                    required={isWitness}
                />
                <p className="text-xs text-muted-foreground">{t('party.file_hint')}</p>
                <FieldError message={errors.file} />
                {progress && <progress value={progress.percentage} max="100" className="w-full" />}
            </div>
            <div className="sm:col-span-2">
                <Button type="submit" disabled={processing}>
                    {t('party.add_evidence')}
                </Button>
            </div>
        </form>
    );
}
