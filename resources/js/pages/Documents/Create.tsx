import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout, { FieldError } from '../../components/AppLayout';

const DOC_TYPES: [string, string][] = [
    ['application', 'Application'],
    ['consultation_minutes', 'Consultation minutes'],
    ['witness_statement', 'Witness statement'],
    ['audio', 'Audio recording'],
    ['survey_plan', 'Survey plan'],
    ['approval', 'Approval'],
    ['court_order', 'Court order'],
    ['gazette', 'Gazette notice'],
    ['photo', 'Photo'],
    ['other', 'Other'],
];

const ENTITY_TYPES = ['parcel', 'application', 'case', 'dispute', 'right', 'decision'];

export default function CreateDocument() {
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
        <AppLayout title="Add evidence">
            <p className="mb-4 text-sm text-zinc-600">
                PDFs, JPEG or PNG images and audio recordings up to 64 MB. Each file is kept under its SHA-256, so any
                later change to it is detected.
            </p>
            <form onSubmit={submit} className="grid max-w-lg gap-3 text-sm">
                <label className="grid gap-1">
                    File
                    <input
                        type="file"
                        accept="application/pdf,image/jpeg,image/png,audio/*"
                        onChange={(event) => setData('file', event.target.files?.[0] ?? null)}
                    />
                    <FieldError message={errors.file} />
                </label>
                <label className="grid gap-1">
                    Type
                    <select
                        value={data.doc_type}
                        onChange={(event) => setData('doc_type', event.target.value)}
                        className="rounded border border-zinc-300 px-2 py-1"
                    >
                        {DOC_TYPES.map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    <FieldError message={errors.doc_type} />
                </label>
                <div className="flex gap-2">
                    <label className="grid gap-1">
                        Attach to
                        <select
                            value={data.entity_type}
                            onChange={(event) => setData('entity_type', event.target.value)}
                            className="rounded border border-zinc-300 px-2 py-1"
                        >
                            {ENTITY_TYPES.map((type) => (
                                <option key={type}>{type}</option>
                            ))}
                        </select>
                    </label>
                    <label className="grid flex-1 gap-1">
                        Reference
                        <input
                            value={data.entity_id}
                            onChange={(event) => setData('entity_id', event.target.value)}
                            placeholder="e.g. REG-2026-0142"
                            className="rounded border border-zinc-300 px-2 py-1"
                        />
                        <FieldError message={errors.entity_id} />
                    </label>
                </div>
                {progress && <progress value={progress.percentage} max="100" />}
                <button type="submit" disabled={processing} className="w-fit rounded bg-zinc-900 px-3 py-1 text-white">
                    Store
                </button>
            </form>
        </AppLayout>
    );
}
