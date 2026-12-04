import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '../../components/AppLayout';

export default function LoginCode() {
    const { data, setData, post, processing, errors } = useForm({ code: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/login/code');
    }

    return (
        <main className="flex min-h-screen items-center justify-center bg-zinc-50 px-4">
            <form onSubmit={submit} className="w-full max-w-sm space-y-4 rounded border border-zinc-200 bg-white p-6">
                <h1 className="text-lg font-semibold">Enter the code we sent by SMS</h1>
                <input
                    inputMode="numeric"
                    autoComplete="one-time-code"
                    maxLength={6}
                    value={data.code}
                    onChange={(event) => setData('code', event.target.value)}
                    className="w-full rounded border border-zinc-300 px-2 py-1.5 text-center text-lg tracking-widest"
                    required
                />
                <FieldError message={errors.code} />
                <button
                    type="submit"
                    disabled={processing}
                    className="w-full rounded bg-zinc-900 py-2 text-sm text-white"
                >
                    Sign in
                </button>
            </form>
        </main>
    );
}
