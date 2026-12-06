export function FieldError({ message }: { message?: string }) {
    return message ? <p className="mt-1 text-sm text-destructive">{message}</p> : null;
}
