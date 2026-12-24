# Running the household budget

The app is one container. It needs Docker and nothing else, and it works without internet access.
The commands work in PowerShell and in a Linux or macOS terminal, but not in the Windows Command
Prompt. In Git Bash on Windows, run `export MSYS_NO_PATHCONV=1` first.

## Start

1. Start the container. Docker downloads the app the first time:

   ```sh
   docker run -d --name budgetapp --hostname "$(hostname)" --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data ghcr.io/dvsmir/budgetapp:1
   ```

   `$(hostname)` fills in the name of your computer. The app needs it for its certificate.

2. Create a user for each person. The command asks for a password:

   ```sh
   docker exec -it budgetapp budget user add anna
   ```

3. Read the address in the log, for example `https://homepc.local:8443`:

   ```sh
   docker logs budgetapp
   ```

4. Open it on any device in your network. The browser warns about the certificate until you
   [install it](#install-the-certificate). On the computer itself, `https://localhost:8443` works too.

### When a device does not find the name

Windows 10 and later, macOS, iPhones and recent versions of Android find names that end with
`.local`. On Linux, the computer that runs the app and the device that opens it need the service
Avahi. If a device still does not find the name:

- Try the name without `.local`, such as `https://homepc:8443`. Many routers know it.
- Use the IP address of the computer. The browser then warns about the certificate, because the
  address is not in it. To add the address, reserve it in your router so that it does not change,
  and start the container with `-e BUDGET_TLS_NAMES=` and the address.
- The firewall of the computer has to allow port 8443 and, for the name, UDP port 5353.

If the page does not open, read the log:

```sh
docker logs budgetapp
```

## Settings

Set them with `-e NAME=value` when you start the container.

| Name | Default | Meaning |
| --- | --- | --- |
| `BUDGET_TLS_NAMES` | not set | More host names and IP addresses for the certificate, separated by commas, such as an own domain. `localhost` and the name of the computer are always in it |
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

The app creates a new certificate when the name of the computer or `BUDGET_TLS_NAMES` changes, and at
a start within 30 days of its end. A certificate is valid for 800 days. After that, install the new one on each device.

### Your own certificate

Mount a folder with the files and set both paths. User 1000 must be able to read them.

```sh
docker run -d --name budgetapp --hostname "$(hostname)" --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data -v /path/to/certs:/certs:ro -e BUDGET_TLS_CERT=/certs/cert.pem -e BUDGET_TLS_KEY=/certs/key.pem ghcr.io/dvsmir/budgetapp:1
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
   docker run --rm -v budgetapp-data:/data --entrypoint sh ghcr.io/dvsmir/budgetapp:1 -ec "cd /data; cp backups/budget-20261213T225226Z.sqlite restored; mkdir -p replaced; mv budget.sqlite* replaced/; mv restored budget.sqlite"
   ```

5. Start the app and compare the balances:

   ```sh
   docker start budgetapp
   ```

## Upgrade

1. Keep the current image, so that you can go back:

   ```sh
   docker tag ghcr.io/dvsmir/budgetapp:1 budgetapp:previous
   ```

2. Download the new version:

   ```sh
   docker pull ghcr.io/dvsmir/budgetapp:1
   ```

3. Replace the container. The data and the certificate stay in the volume:

   ```sh
   docker rm -f budgetapp
   docker run -d --name budgetapp --hostname "$(hostname)" --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data ghcr.io/dvsmir/budgetapp:1
   ```

Start it with the same settings as before. The number at the end of the image name is the main version.
To stay on one version, use its whole number, such as `1.0.0`. The log says which one runs.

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
   docker run -d --name budgetapp --hostname "$(hostname)" --restart unless-stopped -p 8443:8443 -v budgetapp-data:/data budgetapp:previous
   ```
