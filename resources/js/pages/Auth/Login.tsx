import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '../../components/AppLayout';

export default function Login() {
    const { data, setData, post, processing, errors } = useForm({ email: '', password: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/login');
    }

    return (
        <main className="flex min-h-screen items-center justify-center bg-zinc-50 px-4">
            <form onSubmit={submit} className="w-full max-w-sm space-y-4 rounded border border-zinc-200 bg-white p-6">
                <h1 className="text-lg font-semibold">Sign in to SLIMS</h1>
                <label className="block text-sm">
                    Email
                    <input
                        type="email"
                        value={data.email}
                        onChange={(event) => setData('email', event.target.value)}
                        className="mt-1 w-full rounded border border-zinc-300 px-2 py-1.5"
                        autoComplete="username"
                        required
                    />
                    <FieldError message={errors.email} />
                </label>
                <label className="block text-sm">
                    Password
                    <input
                        type="password"
                        value={data.password}
                        onChange={(event) => setData('password', event.target.value)}
                        className="mt-1 w-full rounded border border-zinc-300 px-2 py-1.5"
                        autoComplete="current-password"
                        required
                    />
                    <FieldError message={errors.password} />
                </label>
                <button
                    type="submit"
                    disabled={processing}
                    className="w-full rounded bg-zinc-900 py-2 text-sm text-white"
                >
                    Continue
                </button>
            </form>
        </main>
    );
}
