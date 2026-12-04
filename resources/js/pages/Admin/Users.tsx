import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout, { FieldError } from '../../components/AppLayout';

interface Account {
    id: number;
    name: string;
    email: string;
    phone: string | null;
    last_active_at: string | null;
    disabled_at: string | null;
    disabled_reason: string | null;
    days_idle: number;
}

interface Role {
    id: number;
    role_code: string;
    role_name: string;
    jurisdiction_path: string | null;
}

export default function Users({ users }: { users: { account: Account; roles: Role[] }[] }) {
    return (
        <AppLayout title="Users and roles">
            <table className="w-full text-left text-sm">
                <thead className="text-zinc-500">
                    <tr>
                        <th className="py-2">User</th>
                        <th>Roles</th>
                        <th>Idle</th>
                        <th>Assign a role</th>
                    </tr>
                </thead>
                <tbody>
                    {users.map(({ account, roles }) => (
                        <tr key={account.id} className="border-t border-zinc-200 align-top">
                            <td className="py-2">
                                <div className="font-medium">{account.name}</div>
                                <div className="text-zinc-500">{account.email}</div>
                                {account.disabled_at && (
                                    <div className="text-red-700">Disabled ({account.disabled_reason})</div>
                                )}
                            </td>
                            <td className="py-2">
                                {roles.map((role) => (
                                    <div key={role.id}>
                                        {role.role_code} {role.jurisdiction_path ?? 'national'}{' '}
                                        <Link
                                            href={`/role-assignments/${role.id}`}
                                            method="delete"
                                            as="button"
                                            className="text-zinc-500 underline"
                                        >
                                            revoke
                                        </Link>
                                    </div>
                                ))}
                            </td>
                            <td className={`py-2 ${account.days_idle >= 45 ? 'text-amber-700' : ''}`}>
                                {account.days_idle} days
                            </td>
                            <td className="py-2">
                                <AssignRole userId={account.id} />
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </AppLayout>
    );
}

function AssignRole({ userId }: { userId: number }) {
    const { data, setData, post, processing, errors, reset } = useForm({ role_code: '', jurisdiction_path: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/users/${userId}/role-assignments`, { onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="flex flex-wrap gap-1">
            <input
                placeholder="Role, e.g. CLA"
                value={data.role_code}
                onChange={(event) => setData('role_code', event.target.value.toUpperCase())}
                className="w-24 rounded border border-zinc-300 px-1"
            />
            <input
                placeholder="Jurisdiction, e.g. ces.juba"
                value={data.jurisdiction_path}
                onChange={(event) => setData('jurisdiction_path', event.target.value)}
                className="w-40 rounded border border-zinc-300 px-1"
            />
            <button type="submit" disabled={processing} className="rounded bg-zinc-900 px-2 text-white">
                Assign
            </button>
            <FieldError message={errors.role_code} />
        </form>
    );
}
