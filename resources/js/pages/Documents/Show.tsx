import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout, { FieldError } from '../../components/AppLayout';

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

export default function ShowDocument({ document, integrity, transcripts, canTranscribe }: Props) {
    const isAudio = document.mime_type.startsWith('audio/');

    return (
        <AppLayout title={document.original_name}>
            <IntegrityNotice integrity={integrity} />

            <dl className="mb-6 grid grid-cols-[10rem_1fr] gap-y-1 text-sm">
                <dt className="text-zinc-500">Type</dt>
                <dd>{document.doc_type.replaceAll('_', ' ')}</dd>
                <dt className="text-zinc-500">Format</dt>
                <dd>
                    {document.mime_type}, {(document.size_bytes / 1024).toFixed(0)} KB
                </dd>
                <dt className="text-zinc-500">Stored</dt>
                <dd>
                    {document.created_at} at {document.office_id}
                </dd>
                <dt className="text-zinc-500">SHA-256</dt>
                <dd className="font-mono text-xs break-all">{document.sha256}</dd>
            </dl>

            {integrity.status === 'intact' &&
                (isAudio ? (
                    <audio controls src={`/documents/${document.id}/file`} className="mb-6 w-full" />
                ) : (
                    <a href={`/documents/${document.id}/file`} className="mb-6 inline-block underline">
                        Download
                    </a>
                ))}

            {isAudio && (
                <section>
                    <h2 className="mb-2 font-semibold">Transcripts</h2>
                    {transcripts.length === 0 && <p className="mb-3 text-sm text-zinc-500">No transcript yet.</p>}
                    {transcripts.map((transcript, index) => (
                        <article
                            key={transcript.id}
                            className="mb-3 rounded border border-zinc-200 bg-white p-3 text-sm"
                        >
                            <div className="mb-1 text-zinc-500">
                                Revision {transcript.revision} · {transcript.language} · {transcript.created_at}
                                {index > 0 && ' · superseded'}
                            </div>
                            <p className="whitespace-pre-wrap">{transcript.body}</p>
                        </article>
                    ))}
                    {canTranscribe && <TranscriptForm documentId={document.id} />}
                </section>
            )}
        </AppLayout>
    );
}

function IntegrityNotice({ integrity }: { integrity: Integrity }) {
    if (integrity.status === 'intact') {
        return <p className="mb-4 text-sm text-green-800">The file matches the hash taken when it was stored.</p>;
    }

    return (
        <div role="alert" className="mb-4 rounded border border-red-300 bg-red-50 p-3 text-sm text-red-900">
            {integrity.status === 'missing'
                ? 'The file is missing from the document store.'
                : `The file was altered after it was stored: it now hashes to ${integrity.actual_sha256}.`}{' '}
            Report this to an auditor; the file is not served.
        </div>
    );
}

function TranscriptForm({ documentId }: { documentId: string }) {
    const { data, setData, post, processing, errors, reset } = useForm({ language: 'en', body: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/documents/${documentId}/transcripts`, { onSuccess: () => reset('body') });
    }

    return (
        <form onSubmit={submit} className="grid gap-2 text-sm">
            <select
                aria-label="Language"
                value={data.language}
                onChange={(event) => setData('language', event.target.value)}
                className="w-48 rounded border border-zinc-300 px-2 py-1"
            >
                <option value="en">English</option>
                <option value="ar">Arabic</option>
                <option value="apd">Juba Arabic</option>
                <option value="din">Dinka</option>
                <option value="nus">Nuer</option>
                <option value="bari">Bari</option>
                <option value="zne">Zande</option>
                <option value="other">Other</option>
            </select>
            <textarea
                aria-label="Transcript"
                rows={6}
                value={data.body}
                onChange={(event) => setData('body', event.target.value)}
                className="rounded border border-zinc-300 p-2"
            />
            <FieldError message={errors.body} />
            <button type="submit" disabled={processing} className="w-fit rounded bg-zinc-900 px-3 py-1 text-white">
                Add transcript
            </button>
        </form>
    );
}
