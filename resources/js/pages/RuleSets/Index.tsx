import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout, { FieldError } from '../../components/AppLayout';

interface RuleSetRow {
    id: number;
    version: number | null;
    status: string;
    effective_from: string;
    gazette_ref: string;
    decision_id: string | null;
}

interface Props {
    current: { version: number; values: Record<string, number> };
    ruleSets: RuleSetRow[];
    parameters: string[];
}

export default function Index({ current, ruleSets, parameters }: Props) {
    return (
        <AppLayout title={`Rule set version ${current.version} is in force`}>
            <dl className="mb-6 grid grid-cols-2 gap-x-6 gap-y-1 text-sm">
                {Object.entries(current.values).map(([key, value]) => (
                    <div key={key} className="contents">
                        <dt className="text-zinc-500">{key}</dt>
                        <dd>{value}</dd>
                    </div>
                ))}
            </dl>

            <h2 className="mb-2 font-medium">All versions</h2>
            <ul className="mb-6 space-y-2 text-sm">
                {ruleSets.map((ruleSet) => (
                    <li key={ruleSet.id} className="rounded border border-zinc-200 bg-white p-3">
                        <div>
                            {ruleSet.version ? `Version ${ruleSet.version}` : 'Proposal'}: {ruleSet.status}, effective{' '}
                            {ruleSet.effective_from}, {ruleSet.gazette_ref}
                        </div>
                        {ruleSet.status === 'proposed' && ruleSet.decision_id && (
                            <Decide decisionId={ruleSet.decision_id} />
                        )}
                    </li>
                ))}
            </ul>

            <Propose parameters={parameters} current={current.values} />
        </AppLayout>
    );
}

function Decide({ decisionId }: { decisionId: string }) {
    const { data, setData, post, processing, errors } = useForm({ approve: true, reasons: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/decisions/${decisionId}/outcome`);
    }

    return (
        <form onSubmit={submit} className="mt-2 flex flex-wrap items-center gap-2">
            <select
                value={data.approve ? 'approve' : 'reject'}
                onChange={(event) => setData('approve', event.target.value === 'approve')}
                className="rounded border border-zinc-300 px-1"
            >
                <option value="approve">Approve</option>
                <option value="reject">Reject</option>
            </select>
            <input
                placeholder="Reasons"
                value={data.reasons}
                onChange={(event) => setData('reasons', event.target.value)}
                className="flex-1 rounded border border-zinc-300 px-1"
            />
            <button type="submit" disabled={processing} className="rounded bg-zinc-900 px-2 text-white">
                Decide
            </button>
            <FieldError message={errors.reasons} />
        </form>
    );
}

function Propose({ parameters, current }: { parameters: string[]; current: Record<string, number> }) {
    const { data, setData, post, processing, errors } = useForm({
        effective_from: '',
        gazette_ref: '',
        values: Object.fromEntries(parameters.map((key) => [key, current[key] ?? 0])),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/rule-sets');
    }

    return (
        <form onSubmit={submit} className="space-y-2 rounded border border-zinc-200 bg-white p-4 text-sm">
            <h2 className="font-medium">Propose a new version</h2>
            <label className="block">
                Takes effect (UTC, e.g. 2027-01-01T00:00:00Z)
                <input
                    value={data.effective_from}
                    onChange={(event) => setData('effective_from', event.target.value)}
                    className="mt-1 w-full rounded border border-zinc-300 px-1"
                />
                <FieldError message={errors.effective_from} />
            </label>
            <label className="block">
                Gazette reference
                <input
                    value={data.gazette_ref}
                    onChange={(event) => setData('gazette_ref', event.target.value)}
                    className="mt-1 w-full rounded border border-zinc-300 px-1"
                />
            </label>
            {parameters.map((key) => (
                <label key={key} className="block">
                    {key}
                    <input
                        type="number"
                        step="any"
                        value={data.values[key]}
                        onChange={(event) => setData('values', { ...data.values, [key]: Number(event.target.value) })}
                        className="mt-1 w-full rounded border border-zinc-300 px-1"
                    />
                </label>
            ))}
            <button type="submit" disabled={processing} className="rounded bg-zinc-900 px-3 py-1 text-white">
                Propose
            </button>
        </form>
    );
}
