import Config

# Logs go to RingLogger (`log_attach` over ssh on the Pi), as Nerves' template does.
Application.ensure_all_started(:logger_backends)
LoggerBackends.add(RingLogger)
