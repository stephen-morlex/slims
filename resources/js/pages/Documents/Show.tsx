import { useForm } from '@inertiajs/react';
import { CircleCheck, Download, TriangleAlert } from 'lucide-react';
import type { FormEvent } from 'react';

import AppLayout from '@/components/AppLayout';
import { FieldError } from '@/components/field-error';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

interface Document {
    id: string;
    sha256: string;
    doc_type: string;
    mime_type: string;
    size_bytes: number;
    original_name: string;
    office_id: string;
    created_at: string;
}

interface Transcript {
    id: string;
    revision: number;
    language: string;
    body: string;
    sha256: string;
    created_at: string;
}

type Integrity = { status: 'intact' } | { status: 'altered'; actual_sha256: string } | { status: 'missing' };

interface Props {
    document: Document;
    integrity: Integrity;
    transcripts: Transcript[];
    canTranscribe: boolean;
}

const LANGUAGES = ['en', 'ar', 'apd', 'din', 'nus', 'bari', 'zne', 'other'];

export default function ShowDocument({ document, integrity, transcripts, canTranscribe }: Props) {
    const { t } = useI18n();
    const isAudio = document.mime_type.startsWith('audio/');
    const time = (value: string) => new Date(value).toLocaleString(window.document.documentElement.lang);

    return (
        <AppLayout title={t('documents.title')}>
            <div className="space-y-6">
                <IntegrityNotice integrity={integrity} />

                <Card>
                    <CardHeader>
                        <CardTitle dir="auto" className="rtl:text-right break-all">
                            {document.original_name}
                        </CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-6">
                        <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-[10rem_1fr]">
                            <dt className="text-muted-foreground">{t('documents.type')}</dt>
                            <dd>{t(`documents.types.${document.doc_type}`)}</dd>
                            <dt className="text-muted-foreground">{t('documents.format')}</dt>
                            <dd dir="ltr" className="rtl:text-right">
                                {document.mime_type}, {(document.size_bytes / 1024).toFixed(0)} KB
                            </dd>
                            <dt className="text-muted-foreground">{t('documents.stored')}</dt>
                            <dd>
                                {t('documents.stored_value')
                                    .replace('{time}', time(document.created_at))
                                    .replace('{office}', document.office_id)}
                            </dd>
                            <dt className="text-muted-foreground">SHA-256</dt>
                            <dd dir="ltr" className="rtl:text-right font-mono text-xs break-all">
                                {document.sha256}
                            </dd>
                        </dl>

                        {integrity.status === 'intact' &&
                            (isAudio ? (
                                <audio controls src={`/documents/${document.id}/file`} className="w-full" />
                            ) : (
                                <a
                                    href={`/documents/${document.id}/file`}
                                    className={buttonVariants({ variant: 'outline' })}
                                >
                                    <Download />
                                    {t('documents.download')}
                                </a>
                            ))}
                    </CardContent>
                </Card>

                {isAudio && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('documents.transcripts')}</CardTitle>
                            <CardDescription>{t('documents.transcripts_hint')}</CardDescription>
                        </CardHeader>
                        <CardContent className="space-y-4">
                            {transcripts.length === 0 && (
                                <p className="text-sm text-muted-foreground">{t('documents.no_transcript')}</p>
                            )}
                            {transcripts.map((transcript, index) => (
                                <article key={transcript.id} className="space-y-2 rounded-md border p-4 text-sm">
                                    <div className="flex flex-wrap items-center gap-2 text-muted-foreground">
                                        <span>
                                            {t('documents.revision').replace('{number}', String(transcript.revision))}
                                        </span>
                                        <Badge variant="outline">
                                            {t(`documents.languages.${transcript.language}`)}
                                        </Badge>
                                        <span>{time(transcript.created_at)}</span>
                                        {index > 0 && <Badge variant="secondary">{t('documents.superseded')}</Badge>}
                                    </div>
                                    <p dir="auto" className="whitespace-pre-wrap">
                                        {transcript.body}
                                    </p>
                                </article>
                            ))}
                            {canTranscribe && <TranscriptForm documentId={document.id} />}
                        </CardContent>
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}

function IntegrityNotice({ integrity }: { integrity: Integrity }) {
    const { t } = useI18n();

    if (integrity.status === 'intact') {
        return (
            <Alert>
                <CircleCheck className="text-green-700 dark:text-green-400" />
                <AlertTitle>{t('documents.intact')}</AlertTitle>
            </Alert>
        );
    }

    return (
        <Alert variant="destructive">
            <TriangleAlert />
            <AlertTitle>{integrity.status === 'missing' ? t('documents.missing') : t('documents.altered')}</AlertTitle>
            <AlertDescription>
                {integrity.status === 'altered' && (
                    <p>
                        {t('documents.altered_hash')}{' '}
                        <span dir="ltr" className="font-mono text-xs break-all">
                            {integrity.actual_sha256}
                        </span>
                    </p>
                )}
                <p>{t('documents.report')}</p>
            </AlertDescription>
        </Alert>
    );
}

function TranscriptForm({ documentId }: { documentId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({ language: 'en', body: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/documents/${documentId}/transcripts`, { onSuccess: () => reset('body') });
    }

    return (
        <form onSubmit={submit} className="grid gap-4 border-t pt-4">
            <div className="space-y-2">
                <Label htmlFor="language">{t('documents.language')}</Label>
                <NativeSelect
                    id="language"
                    wrapperClassName="w-48"
                    value={data.language}
                    onChange={(event) => setData('language', event.target.value)}
                >
                    {LANGUAGES.map((language) => (
                        <NativeSelectOption key={language} value={language}>
                            {t(`documents.languages.${language}`)}
                        </NativeSelectOption>
                    ))}
                </NativeSelect>
                <FieldError message={errors.language} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="body">{t('documents.transcript')}</Label>
                <Textarea
                    id="body"
                    dir="auto"
                    rows={6}
                    value={data.body}
                    onChange={(event) => setData('body', event.target.value)}
                />
                <FieldError message={errors.body} />
            </div>
            <div>
                <Button type="submit" disabled={processing}>
                    {t('documents.add_transcript')}
                </Button>
            </div>
        </form>
    );
}
