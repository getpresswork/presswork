# Run a server

The Presswork server keeps the shared projects, the accounts, the tickets, the revisions, and the library of your organizations. It runs on Linux on x86_64 or aarch64, and it needs PostgreSQL. CI tests it with PostgreSQL 17.

The server has no Transport Layer Security (TLS). Put a reverse proxy in front of it for HTTP over TLS (HTTPS), for example Caddy or nginx.

You can run the server in two ways:

- **Docker Compose** with the container image. The image contains the server, OCRmyPDF, and the English data of Tesseract for optical character recognition (OCR).
- **systemd** with the server archive from the releases. You install PostgreSQL and the OCR tools.

## Docker Compose

1. Get `compose.yaml` from [the repository](https://github.com/getpresswork/presswork/blob/main/packaging/server/compose.yaml) or from the server archive. Put it in an empty folder.
2. In the same folder, make the file `.env` with a password for the database. Use only letters and digits. `openssl rand -hex 24` gives a good password.

   ```sh
   PRESSWORK_DATABASE_PASSWORD=<password>
   ```

3. Start the database and the server:

   ```sh
   docker compose up --detach
   ```

4. Make the first organization. The command writes an invite for its administrator:

   ```sh
   docker compose exec server presswork-server create-organization --name "Example Press" --administrator ann@example.com
   ```

The file `.env` can also set these variables:

| Variable | Default | Use |
| --- | --- | --- |
| `PRESSWORK_IMAGE` | `ghcr.io/getpresswork/presswork-server:latest` | The server image. |
| `PRESSWORK_PORT` | `127.0.0.1:8080` | The address and the port on the host. |
| `PRESSWORK_TRUST_FORWARDED` | `false` | Set `true` only behind a reverse proxy that adds `X-Forwarded-For`. |

To install a new release:

```sh
docker compose pull
docker compose up --detach
```

## systemd

These steps are for Debian and Ubuntu. Download the archive `presswork-server-<version>-<target>.tar.gz` from the releases, and extract it.

1. Install PostgreSQL and the OCR tools:

   ```sh
   sudo apt-get install postgresql ocrmypdf tesseract-ocr-eng
   ```

2. Make a database user and a database. The first command asks for a password:

   ```sh
   sudo -u postgres createuser --pwprompt presswork
   sudo -u postgres createdb --owner presswork presswork
   ```

3. Make a system user for the server:

   ```sh
   sudo useradd --system --user-group --home-dir /var/lib/presswork --no-create-home --shell /usr/sbin/nologin presswork
   ```

4. Install the program, the settings file, and the unit:

   ```sh
   sudo install --mode 755 presswork-server /usr/local/bin/
   sudo install -D --mode 640 --group presswork server.toml /etc/presswork/server.toml
   sudo install --mode 644 presswork-server.service /etc/systemd/system/
   ```

5. In `/etc/presswork/server.toml`, replace `change-this-password` with the password from step 2.
6. Start the server:

   ```sh
   sudo systemctl daemon-reload
   sudo systemctl enable --now presswork-server
   ```

7. Make the first organization:

   ```sh
   sudo -u presswork PRESSWORK_CONFIG=/etc/presswork/server.toml presswork-server create-organization --name "Example Press" --administrator ann@example.com
   ```

To read the logs, use `journalctl --unit presswork-server`.

## Accounts

Without email, the administrator gives each invite and each reset to the person. With email, the server also sends them. Refer to [Email](#email).

| Command | Result |
| --- | --- |
| `presswork-server create-organization --name "Example Press" --administrator ann@example.com` | A new organization, and an invite for its first administrator. |
| `presswork-server invite --organization <ID> --email bob@example.com --role member` | An invite for a member or an administrator. The default role is `member`. |
| `presswork-server reset-password --email ann@example.com` | A password reset, valid for 24 hours. The person types it in the desktop application. |
| `presswork-server two-factor-off --email ann@example.com` | Turns off two-factor sign-in for a person who lost the phone and the recovery codes. The recovery codes are deleted. |

With Docker Compose, put `docker compose exec server` before each command. An invite is valid for 7 days and for one use. Refer to [Connect to a server](connect.md#get-an-account) for the next step.

Add `--message` to `create-organization`, `invite`, or `reset-password` to get a message that you can send to the person as it is. The message has the steps, the server address, and the token. If the person pastes the full message into the token field of the server dialog, Presswork fills in the server address and the token. The message needs `public_url` (`PRESSWORK_PUBLIC_URL`). Without it, the command writes only the token and asks you to set the address. On Fly.io:

```sh
fly ssh console -C "presswork-server invite --organization <ID> --email bob@example.com --message"
```

### Server administrators

A server administrator sees the whole server in the desktop application: its state, all organizations, and all users. Give the role to your own account after you accepted the first invite:

```sh
presswork-server server-admin --email ann@example.com
```

To remove the role, add `--remove`. Sign in again in the desktop application to see the change.

After the first administrator has an account, the administrators can manage the members in the desktop application. Refer to [Administration](connect.md#administration).

## Fly.io

The folder `packaging/fly` contains a configuration for [Fly.io](https://fly.io). It has one machine with 1 GB of memory, a volume for the data folder, and Managed Postgres. To use it for your own server, change `app` and `PRESSWORK_PUBLIC_URL` in `fly.toml`, then:

```sh
fly apps create <app>
fly mpg create --name <app>-db --region iad --plan Dev-256
fly mpg attach <cluster ID> -a <app> --variable-name PRESSWORK_DATABASE_URL
fly volumes create presswork_data -a <app> --region iad --size 3
cd packaging/fly
fly deploy --ha=false --build-arg VERSION=<release>
```

Run only one machine. The server keeps the live state in memory, and the volume connects to one machine. To run a server command, use `fly ssh console -a <app>`, then `setpriv --reuid=presswork --regid=presswork --init-groups presswork-server <command>`. Copy the backups from `/var/lib/presswork/backups` to a different place with `fly ssh sftp get`.

## Settings
The environment variable `PRESSWORK_CONFIG` gives the path of the settings file. Each setting also has an environment variable.

| Setting | Environment variable | Default | Use |
| --- | --- | --- | --- |
| `listen` | `PRESSWORK_LISTEN` | `127.0.0.1:8080` | The address and the port of the API. |
| `database_url` | `PRESSWORK_DATABASE_URL` | None. Necessary. | The PostgreSQL connection URL. |
| `data` | `PRESSWORK_DATA` | `data` | The folder for the library files and the search index. |
| `trust_forwarded` | `PRESSWORK_TRUST_FORWARDED` | `false` | Use the `X-Forwarded-For` header for the sign-in limits. |
| `ocrmypdf` | `PRESSWORK_OCRMYPDF` | `ocrmypdf` | The OCRmyPDF program. An empty value turns OCR off. |
| `ocr_languages` | `PRESSWORK_OCR_LANGUAGES` | `eng` | The Tesseract languages for editions without Tesseract data, for example `eng+deu`. |
| `smtp_url` | `PRESSWORK_SMTP_URL` | None. Email is off. | The Simple Mail Transfer Protocol (SMTP) server for email, for example `smtps://user:password@mail.example.com`. |
| `mail_from` | `PRESSWORK_MAIL_FROM` | None. Necessary with `smtp_url`. | The sender of the email, for example `Presswork <presswork@example.com>`. |
| `public_url` | `PRESSWORK_PUBLIC_URL` | None | The server address that users type in the desktop application. The email gives this address. |
| None | `PRESSWORK_ANTHROPIC_API_KEY` | None. Claude is off. | The key for Claude. Refer to [Claude](#claude). |
| `claude_quick_model` | `PRESSWORK_CLAUDE_QUICK_MODEL` | `claude-haiku-5-5` | The Claude model that reads each table first. |
| `claude_careful_model` | `PRESSWORK_CLAUDE_CAREFUL_MODEL` | `claude-opus-5-6` | The Claude model that reads a table again if a person asks for it. |

The server refuses a settings file with an unknown key. At the start, it applies the new database migrations.

## Claude

Claude can [lift a table](tasks-chat-library.md#lift-a-table) out of a book. The server sends the requests, so the key stays on the server, and no desktop application gets it.

1. Make an API key in the [Claude Console](https://platform.claude.com). If you give this key its own workspace there, you can also set a limit for its costs in the Console.
2. Give the key to the server in the environment variable `PRESSWORK_ANTHROPIC_API_KEY`. The settings file cannot contain it.
   - With Docker Compose, put it in `.env`, then use `docker compose up --detach`.
   - With systemd, put it in the file `/etc/presswork/presswork.env`, which only `root` must be able to read. Then use `sudo systemctl restart presswork-server`.
   - On Fly.io, use `fly secrets set -a <app> PRESSWORK_ANTHROPIC_API_KEY=<key>`.
3. In the desktop application, an administrator of an organization sets the limit for each month and selects the persons. Refer to [Administration](connect.md#administration).

Without a limit, Claude is off for the organization. Before each request, the server reserves the highest possible cost of the table, so the costs of a month stay below the limit. The server calculates the costs from the public prices of the models. For a model without a known price, it uses the highest price of all models.

Claude gets the picture of the table and the text in it. Presswork adds no names of persons, projects, or organizations. The default careful model, Claude Opus 5.6, needs data retention of 30 days at Anthropic.

## Email

With `smtp_url` and `mail_from`, the server sends email:

- An invite goes to its email address. This includes the invite for the first administrator of a new organization that a server administrator makes in the desktop application.
- A reset token that a server administrator makes goes to the user.
- A user who forgot the password can ask for a reset token in the desktop application. The server sends it only to the email address of an account. The answer is the same for each address, so nobody can find out which addresses have accounts. Each email address can ask 5 times in 15 minutes, and each network 20 times.
- Each user gets a summary of the unread notifications each day, or each week, or never, as the user selects in the desktop application. A notification goes into a summary only one time, and only when it is unread for one hour or more. The server checks every 15 minutes.

The desktop application still shows each token to the administrator, and the server commands still print them. The commands send no email.

The URL forms of `smtp_url`:

| URL | Connection |
| --- | --- |
| `smtps://user:password@mail.example.com` | TLS from the start, port 465. |
| `smtp://user:password@mail.example.com:587?tls=required` | STARTTLS, port 587. |
| `smtp://localhost:25` | No encryption. Use this only for a mail server on the same computer. |

Write special characters in the user name and the password with percent encoding, for example `%40` for `@`. The settings file contains the SMTP password, so only the user of the server must be able to read it. With Docker Compose, put `PRESSWORK_SMTP_URL`, `PRESSWORK_MAIL_FROM`, and `PRESSWORK_PUBLIC_URL` in `.env`.

The server sends the email after it answers the request. If the mail server refuses an email, the server log has a warning. The log does not contain the token.

## Backups

The command `backup` writes the database and the library files to one `.tar.gz` file. The server can run during a backup. With Docker Compose:

```sh
docker compose exec server presswork-server backup --output /var/lib/presswork/presswork-backup.tar.gz
docker compose cp server:/var/lib/presswork/presswork-backup.tar.gz .
```

With systemd:

```sh
sudo -u presswork PRESSWORK_CONFIG=/etc/presswork/server.toml presswork-server backup --output /var/lib/presswork/presswork-backup.tar.gz
```

Keep the backup files on a different computer. The command does not write over a file.

### Scheduled backups

Set `backup_folder` to make a backup each day. The server writes `presswork-<time>.tar.gz` at `backup_time` (UTC), reads the file again to check it, and removes the oldest of these files over `backup_keep`. The server log shows the result of each backup.

| Setting | Environment variable | Default | Use |
| --- | --- | --- | --- |
| `backup_folder` | `PRESSWORK_BACKUP_FOLDER` | None. The daily backups are off. | The folder for the daily backups. |
| `backup_time` | `PRESSWORK_BACKUP_TIME` | `03:00` | The time of the backup in UTC. |
| `backup_keep` | `PRESSWORK_BACKUP_KEEP` | `7` | The number of backups that stay. |

With Docker Compose, add this line to `.env`, then start the server again with `docker compose up --detach`:

```sh
PRESSWORK_BACKUP_FOLDER=/var/lib/presswork/backups
```

The files are then in the volume `data`. Copy them to a different computer, for example each day with `docker compose cp`.

To check a backup file, use `check-backup`. It needs no database:

```sh
presswork-server check-backup --input presswork-backup.tar.gz
```

### Off-site copies

The scheduled backups are on the same disk as the server data. If this disk is lost, the backups are lost too. To prevent this, the server can send a copy of each scheduled backup to S3-compatible object storage. Examples are Tigris on Fly.io, Cloudflare R2, Backblaze B2, and Amazon S3.

After the server writes and checks a scheduled backup, it sends a copy to the bucket. Then it removes the oldest copies in the bucket over `backup_keep`. It removes only `presswork-<time>.tar.gz` files in the prefix folder. If the copy fails, the backup in `backup_folder` stays. The server log and the **Server** page of the desktop application then show the error.

| Setting | Environment variable | Default | Use |
| --- | --- | --- | --- |
| `backup_s3_bucket` | `PRESSWORK_BACKUP_S3_BUCKET` | None. Off-site copies are off. | The name of the bucket. |
| `backup_s3_endpoint` | `PRESSWORK_BACKUP_S3_ENDPOINT` | None. Amazon S3. | The S3 address of the provider. |
| `backup_s3_region` | `PRESSWORK_BACKUP_S3_REGION` | `auto` | The region of the bucket. |
| `backup_s3_prefix` | `PRESSWORK_BACKUP_S3_PREFIX` | `presswork` | The folder in the bucket for the copies. |
| None | `AWS_ACCESS_KEY_ID` | None. Necessary with a bucket. | The ID of the access key. |
| None | `AWS_SECRET_ACCESS_KEY` | None. Necessary with a bucket. | The secret of the access key. |

The keys come only from the environment. The settings file cannot contain them. If `backup_s3_bucket` has a value but a key is missing, the server does not start. Off-site copies also need `backup_folder`.

| Provider | `backup_s3_endpoint` | `backup_s3_region` |
| --- | --- | --- |
| Tigris | `https://fly.storage.tigris.dev` | `auto` |
| Cloudflare R2 | `https://<account ID>.r2.cloudflarestorage.com` | `auto` |
| Backblaze B2 | `https://s3.<region>.backblazeb2.com` | The region of the bucket, for example `us-west-004`. |
| Amazon S3 | None | The region of the bucket, for example `us-east-1`. |

Use a bucket only for the backups. Make an access key that can read, write, list, and delete only in this bucket. Each copy has the size of a backup file, and the bucket keeps `backup_keep` copies. Examine the prices of your provider. Some providers have no cost for a small quantity of data.

To turn on off-site copies on Fly.io with Tigris:

1. Make a bucket. This command also sets the secrets `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` of the app:

   ```sh
   fly storage create -a <app> --name <app>-backups
   ```

2. Set the bucket and the endpoint. Fly.io then starts the machine again with the new settings:

   ```sh
   fly secrets set -a <app> PRESSWORK_BACKUP_S3_BUCKET=<app>-backups PRESSWORK_BACKUP_S3_ENDPOINT=https://fly.storage.tigris.dev
   ```

To use a different provider on Fly.io, make the bucket and the access key at the provider. Then set the four values with one command, so that the server always has all of them:

```sh
fly secrets set -a <app> PRESSWORK_BACKUP_S3_BUCKET=<bucket> PRESSWORK_BACKUP_S3_ENDPOINT=<endpoint> AWS_ACCESS_KEY_ID=<key ID> AWS_SECRET_ACCESS_KEY=<secret>
```

If the region is not `auto`, also set `PRESSWORK_BACKUP_S3_REGION`. A bucket at a different provider also keeps the backups safe if you cannot use your Fly.io account.

With Docker Compose, add the values to `.env`, then start the server again with `docker compose up --detach`. The `.env` file then contains the secret, so only the administrator must be able to read it. With systemd, put the bucket settings in the settings file and the keys in the environment of the service. For example, use `Environment=` in a drop-in file that only root can read.

After the next scheduled backup, the **Server** page shows the last copy. The server log has the message "The backup was copied off site". To restore from a copy, download the file from the bucket with the tools of the provider. Then follow the steps in [Restore](#restore).

### Restore

The command `restore` reads a backup into a new server with an empty database and an empty data folder. Use the same Presswork release that made the backup. After the restore, install the new release if necessary.

1. Stop the server.
2. Restore the backup. With Docker Compose:

   ```sh
   docker compose cp presswork-backup.tar.gz server:/var/lib/presswork/
   docker compose run --rm server restore --input /var/lib/presswork/presswork-backup.tar.gz
   ```

   With systemd, run `presswork-server restore --input <file>` as the `presswork` user with `PRESSWORK_CONFIG`.

3. Start the server. At the start, it makes the search index again.

The restore stops with a message if the database contains data or the data folder contains library files. It also stops if the backup is from a different release, or if the file is damaged.

## Health checks

| Path | Answer |
| --- | --- |
| `GET /api/v1/health/live` | 200 when the server process runs. |
| `GET /api/v1/health/ready` | 200 when the server can use its database, and 503 when it cannot. |

For more details, refer to the [server chapter of the design book](../book/design/server.html).
