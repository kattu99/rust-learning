FROM python:3.12-slim

COPY --from=ghcr.io/astral-sh/uv:0.12.9 /uv /bin/uv

# Use the interpreter already in the base image rather than letting uv
# download a second copy of 3.12.
ENV UV_PYTHON_PREFERENCE=only-system

WORKDIR /app

# Dependencies come from the same lockfile used locally, and land in their own
# layer so editing main.py doesn't reinstall them.
COPY pyproject.toml uv.lock ./
RUN uv sync --locked --no-dev

COPY main.py ./

ENV PATH="/app/.venv/bin:$PATH"

CMD ["python", "main.py"]
