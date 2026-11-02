import { commands, events, type AppError } from './bindings';

export * from './bindings';

export async function unwrap<T>(
  promise: Promise<{ status: 'ok'; data: T } | { status: 'error'; error: AppError }>
): Promise<T> {
  const result = await promise;
  if (result.status === 'ok') {
    return result.data;
  }
  throw result.error;
}

export { commands, events };
