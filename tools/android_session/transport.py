"""Transfer one endpoint to a session worker, without selecting its authority."""


def launch_peer(stack, process, driver, program, logs, channel, name, *flags):
    """Consume the parent's copy even when service admission or spawn fails.

    Audio, netd and Health all pass one endpoint in the same argv slot.
    process owns validation and duplicates or passes the descriptor during
    entry. Only after entry does the stack own the worker's lifetime.
    Retaining the original endpoint here could keep its peer waiting for EOF.
    """
    try:
        fd = channel.fileno()
        return stack.enter_context(process([driver, program, str(fd), *flags], [fd], logs, name))
    finally:
        channel.close()
