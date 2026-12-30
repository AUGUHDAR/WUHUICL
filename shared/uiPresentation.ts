/** Display helpers only: never rename files or change operation identities. */
export function terracottaRole(state: { phase: string; room?: string; url?: string } | null) {
    return state?.phase === 'ready'
        ? state.url
            ? 'guest'
            : state.room
              ? 'host'
              : 'none'
        : state?.phase === 'joining'
          ? 'guest'
          : state?.phase === 'hosting'
            ? 'host'
            : 'none';
}
