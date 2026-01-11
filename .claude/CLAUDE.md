# Guidelines

## Coding Style

- Avoid the need to explicity declare lifetimes. The less lifetime annotations in the code the better, unless specifically asked otherwise, which will usually be in the name of performance.
- Cloning values is perfectly find if the alternative results in extra complexity and more difficult to read code.

## Architecture

- Frontend: If directed to use a templating enginge, use Askama (https://askama.readthedocs.io/en/stable/), otherwise use HTMX (https://htmx.org/).
- Backend: Unless otherwise directed, use Axum (https://docs.rs/axum/latest/axum/) for any webservers.
- Database: Unless otherwise directed, use SQLite and use a file-based DB. If directed to use Postgres, use Podman to start a Postgres container. If a docker-compose.yml file does not already exist with a Postgres database image, create a simple one for use in the project.

## Documentation

- If it does not yet exist, create a `/_notes/clones.md` file that will be used to track cloned values in the codebase. Track filename and linenumber the varialbe being cloned.
- Every time a clone is used, please document it so that we can revisit it later and see if it can be refactored for optimization.
