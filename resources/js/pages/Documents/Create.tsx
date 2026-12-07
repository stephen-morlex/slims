import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout from '@/components/AppLayout';
import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useI18n } from '@/lib/i18n';

const DOC_TYPES = [
    'application',
    'consultation_minutes',
    'witness_statement',
    'audio',
    'survey_plan',
    'approval',
    'court_order',
    'gazette',
    'photo',
    'other',
];

const ENTITY_TYPES = ['parcel', 'application', 'case', 'dispute', 'right', 'decision'];

export default function CreateDocument() {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, progress } = useForm<{
        file: File | null;
        doc_type: string;
        entity_type: string;
        entity_id: string;
    }>({ file: null, doc_type: 'application', entity_type: 'case', entity_id: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/documents', { forceFormData: true });
    }

    return (
        <AppLayout title={t('documents.create_title')}>
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>{t('documents.create_title')}</CardTitle>
                    <CardDescription>{t('documents.create_hint')}</CardDescription>
                </CardHeader>
                <CardContent>
                    <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
                        <div className="space-y-2 sm:col-span-2">
                            <Label htmlFor="file">{t('documents.file')}</Label>
                            <Input
                                id="file"
                                type="file"
                                accept="application/pdf,image/jpeg,image/png,audio/*"
                                onChange={(event) => setData('file', event.target.files?.[0] ?? null)}
                            />
                            <FieldError message={errors.file} />
                        </div>
                        <div className="space-y-2 sm:col-span-2">
                            <Label htmlFor="doc_type">{t('documents.type')}</Label>
                            <NativeSelect
                                id="doc_type"
                                wrapperClassName="w-full"
                                value={data.doc_type}
                                onChange={(event) => setData('doc_type', event.target.value)}
                            >
                                {DOC_TYPES.map((type) => (
                                    <NativeSelectOption key={type} value={type}>
                                        {t(`documents.types.${type}`)}
                                    </NativeSelectOption>
                                ))}
                            </NativeSelect>
                            <FieldError message={errors.doc_type} />
                        </div>
                        <div className="space-y-2">
                            <Label htmlFor="entity_type">{t('documents.attach_to')}</Label>
                            <NativeSelect
                                id="entity_type"
                                wrapperClassName="w-full"
                                value={data.entity_type}
                                onChange={(event) => setData('entity_type', event.target.value)}
                            >
                                {ENTITY_TYPES.map((type) => (
                                    <NativeSelectOption key={type} value={type}>
                                        {t(`documents.entities.${type}`)}
                                    </NativeSelectOption>
                                ))}
                            </NativeSelect>
                            <FieldError message={errors.entity_type} />
                        </div>
                        <div className="space-y-2">
                            <Label htmlFor="entity_id">{t('documents.reference')}</Label>
                            <Input
                                id="entity_id"
                                dir="ltr"
                                placeholder={t('documents.reference_placeholder')}
                                value={data.entity_id}
                                onChange={(event) => setData('entity_id', event.target.value)}
                            />
                            <FieldError message={errors.entity_id} />
                        </div>
                        {progress && (
                            <div
                                role="progressbar"
                                aria-label={t('documents.uploading')}
                                aria-valuenow={progress.percentage}
                                aria-valuemin={0}
                                aria-valuemax={100}
                                className="h-2 overflow-hidden rounded-full bg-muted sm:col-span-2"
                            >
                                <div
                                    className="h-full bg-primary transition-[width]"
                                    style={{ width: `${progress.percentage ?? 0}%` }}
                                />
                            </div>
                        )}
                        <div className="sm:col-span-2">
                            <Button type="submit" disabled={processing}>
                                {t('documents.store')}
                            </Button>
                        </div>
                    </form>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
