# Running the household budget

The app is one container. It needs Docker and nothing else, and it works without internet access.
The commands work in PowerShell and in a Linux or macOS terminal. In Git Bash on Windows, run
`export MSYS_NO_PATHCONV=1` first.

## Start

1. Find the address of the computer that runs the app, for example `192.168.1.10`. Reserve it in
   your router so that it does not change.

2. In the folder of this repository, build the image:

   ```sh
   docker build -t budgetapp .
   ```

3. Start the container. Replace `192.168.1.10` with your address:

   ```sh
   docker run -d --name budgetapp --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -e BUDGET_TLS_NAMES=localhost,192.168.1.10 budgetapp
   ```

4. Create a user for each person. The command asks for a password:

   ```sh
   docker exec -it budgetapp budget user add anna
   ```

5. Open `https://192.168.1.10:8443`. The browser warns about the certificate until you
   [install it](#install-the-certificate).

If the page does not open, read the log:

```sh
docker logs budgetapp
```

## Settings

Set them with `-e NAME=value` when you start the container.

| Name | Default | Meaning |
| --- | --- | --- |
| `BUDGET_TLS_NAMES` | `localhost` | Host names and IP addresses that you use to open the app, separated by commas |
| `BUDGET_TLS_CERT`, `BUDGET_TLS_KEY` | not set | Your own certificate and key as PEM files. Set both or neither |
| `BUDGET_PORT` | `8443` | Port inside the container. To change only the outside port, use `-p 9000:8443` |
| `BUDGET_DATA_DIR` | `/data` | Folder for all data |
| `BUDGET_WEB_DIR` | `/app/web` | Folder with the web app. There is no need to change it |

All data is in the volume `budgetapp-data`: the database, the backups and the certificate. Keep it
private. The certificate key in it could be used to imitate other websites on devices that trust
your certificate.

To use a normal folder instead of a volume, replace `budgetapp-data` with its full path. On Linux,
the folder must belong to user 1000: `sudo chown 1000:1000 /path/to/folder`.

## Users

There is no sign-up in the app. If someone forgets their password, set a new one. This also logs
them out on all their devices:

```sh
docker exec -it budgetapp budget user set-password anna
```

Both people see and can change everything.

## Install the certificate

The app creates its own certificate, so each device shows a warning at first. You can accept the
warning, or install the certificate once on each device to remove it. Copy it out of the container:

```sh
docker cp budgetapp:/data/tls/cert.pem budget.crt
```

Send `budget.crt` to the device, for example by email. The file is not secret. Menu names can differ
a little between versions.

- **Windows** (Chrome and Edge): run `certutil -user -addstore Root budget.crt` and confirm.
- **macOS** (Safari and Chrome): open the file to add it to Keychain Access. Open the certificate
  there, expand *Trust* and choose *Always Trust*.
- **iPhone and iPad**: open the file, then go to *Settings > General > VPN & Device Management* and
  install the profile. Then go to *Settings > General > About > Certificate Trust Settings* and
  turn the certificate on. Both steps are needed.
- **Android**: go to *Settings > Security > Encryption & credentials > Install a certificate >
  CA certificate* and choose the file.
- **Firefox** on a computer: go to *Settings > Privacy & Security > View Certificates >
  Authorities > Import*, and trust it for websites.

The app creates a new certificate when you change `BUDGET_TLS_NAMES`, and at a start within 30 days
of its end. A certificate is valid for 800 days. After that, install the new one on each device.

### Your own certificate

Mount a folder with the files and set both paths. User 1000 must be able to read them.

```sh
docker run -d --name budgetapp --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -v /path/to/certs:/certs:ro -e BUDGET_TLS_CERT=/certs/cert.pem -e BUDGET_TLS_KEY=/certs/key.pem budgetapp
```

The app does not start if the files are missing, do not belong together or have expired. The log
says which. After you renew the files, restart the container.

## Backups

The app saves a copy of the database every day in `backups` in the data folder, and keeps the
latest 30. The time in the file names is UTC.

These copies are on the same disk as the database. Regularly copy them to another machine:

```sh
docker cp budgetapp:/data/backups ./budget-backups
```

### Restore a backup

This replaces all data with the data from the time of the backup. Entries added later are not in it.

1. List the backups and choose one:

   ```sh
   docker exec budgetapp ls /data/backups
   ```

2. If the backup is on another machine, copy it to the data folder first:

   ```sh
   docker cp ./budget-backups/budget-20261213T225226Z.sqlite budgetapp:/data/backups/
   ```

3. Stop the app:

   ```sh
   docker stop budgetapp
   ```

4. Put the backup in place of the database. Replace the file name with the one you chose. The
   database you had goes to the folder `replaced`.

   ```sh
   docker run --rm -v budgetapp-data:/data --entrypoint sh budgetapp -ec "cd /data; cp backups/budget-20261213T225226Z.sqlite restored; mkdir -p replaced; mv budget.sqlite* replaced/; mv restored budget.sqlite"
   ```

5. Start the app and compare the balances:

   ```sh
   docker start budgetapp
   ```

## Upgrade

1. Keep the current image, so that you can go back:

   ```sh
   docker tag budgetapp budgetapp:previous
   ```

2. Get the new version of this repository and build the image:

   ```sh
   docker build -t budgetapp .
   ```

3. Replace the container. The data stays in the volume:

   ```sh
   docker rm -f budgetapp
   docker run -d --name budgetapp --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -e BUDGET_TLS_NAMES=localhost,192.168.1.10 budgetapp
   ```

If the new version changes the structure of the database, it makes a backup first. The log then has
the line `backup before the database upgrade` with the file name.

### Go back to the previous version

1. Remove the container:

   ```sh
   docker rm -f budgetapp
   ```

2. If the log had a `backup before the database upgrade`, restore that backup with the command in
   step 4 of [Restore a backup](#restore-a-backup). The previous version does not start with a newer
   database.

3. Start the previous version:

   ```sh
   docker run -d --name budgetapp --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -e BUDGET_TLS_NAMES=localhost,192.168.1.10 budgetapp:previous
   ```
