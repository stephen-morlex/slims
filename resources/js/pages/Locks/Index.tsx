import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout, { FieldError } from '../../components/AppLayout';

interface HeldLock {
    id: string;
    parcel_id: string;
    county: string;
    payam: string;
    case_ref: string;
    expires_at: string;
    minutes_left: number;
}

interface Props {
    locks: HeldLock[];
    officeId: string;
    issuesLocks: boolean;
    warningMinutes: number;
}

export default function Locks({ locks, officeId, issuesLocks, warningMinutes }: Props) {
    const { data, setData, post, processing, errors, reset } = useForm({ parcel_id: '', case_ref: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/parcel-locks', { onSuccess: () => reset() });
    }

    const expiring = locks.filter((lock) => lock.minutes_left < warningMinutes);

    return (
        <AppLayout title="Parcel locks">
            <p className="mb-4 text-sm text-zinc-600">
                A rights-changing decision needs this office ({officeId}) to hold the parcel's lock.{' '}
                {issuesLocks ? 'This state hub issues locks.' : 'Requests go to the state hub, so they need a link.'}
            </p>

            {expiring.length > 0 && (
                <div
                    role="alert"
                    className="mb-4 rounded border border-amber-300 bg-amber-50 p-3 text-sm text-amber-900"
                >
                    {expiring.length === 1 ? 'One lock expires' : `${expiring.length} locks expire`} within{' '}
                    {warningMinutes} minutes. Finish the decision or request the lock again.
                </div>
            )}

            <form onSubmit={submit} className="mb-6 flex flex-wrap items-start gap-2 text-sm">
                <div>
                    <input
                        aria-label="Parcel ID"
                        placeholder="Parcel ID"
                        value={data.parcel_id}
                        onChange={(event) => setData('parcel_id', event.target.value.trim())}
                        className="w-80 rounded border border-zinc-300 px-2 py-1"
                    />
                    <FieldError message={errors.parcel_id} />
                </div>
                <div>
                    <input
                        aria-label="Case reference"
                        placeholder="Case reference, e.g. REG-2026-0142"
                        value={data.case_ref}
                        onChange={(event) => setData('case_ref', event.target.value)}
                        className="w-64 rounded border border-zinc-300 px-2 py-1"
                    />
                    <FieldError message={errors.case_ref} />
                </div>
                <button type="submit" disabled={processing} className="rounded bg-zinc-900 px-3 py-1 text-white">
                    Request lock
                </button>
            </form>

            {locks.length === 0 ? (
                <p className="text-sm text-zinc-500">This office holds no parcel locks.</p>
            ) : (
                <table className="w-full text-left text-sm">
                    <thead className="text-zinc-500">
                        <tr>
                            <th className="py-2">Parcel</th>
                            <th>Case</th>
                            <th>Expires</th>
                            <th />
                        </tr>
                    </thead>
                    <tbody>
                        {locks.map((lock) => (
                            <tr key={lock.id} className="border-t border-zinc-200">
                                <td className="py-2">
                                    <div className="font-mono text-xs">{lock.parcel_id}</div>
                                    <div className="text-zinc-500">
                                        {lock.payam}, {lock.county}
                                    </div>
                                </td>
                                <td>{lock.case_ref}</td>
                                <td className={lock.minutes_left < warningMinutes ? 'font-medium text-amber-700' : ''}>
                                    in {lock.minutes_left} min
                                </td>
                                <td className="text-right">
                                    <Link
                                        href={`/parcel-locks/${lock.id}`}
                                        method="delete"
                                        as="button"
                                        className="text-zinc-500 underline"
                                    >
                                        Release
                                    </Link>
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            )}
        </AppLayout>
    );
}
