#!/usr/bin/env bash
# =============================================================================
# FitMentor — one-shot EC2 deployment
#
# Run ON the EC2 instance (Amazon Linux 2023) as ec2-user:
#   curl -fsSL https://raw.githubusercontent.com/Saptarshi2006/FitMentor/main/deploy/ec2-deploy.sh | bash
# or from a clone:
#   bash deploy/ec2-deploy.sh
#
# What it does:
#   1. Installs Docker (if missing) + enables it
#   2. Ensures 4GB swap (t3.micro OOMs during Rust builds without it)
#   3. Clones/pulls the repo
#   4. Installs deploy/env.prod as .env (if .env not present yet)
#   5. Builds and starts the full stack (API, WS, planner, Postgres, Redis, Caddy)
#   6. Waits for https://40-192-40-60.sslip.io/v1/health
# =============================================================================
set -euo pipefail

REPO_URL="https://github.com/Saptarshi2006/FitMentor.git"
REPO_DIR="${REPO_DIR:-$HOME/FitMentor}"
COMPOSE_FILE="docker-compose.prod.yml"
HEALTH_URL="https://40-192-40-60.sslip.io/v1/health"
EXPECTED_VARS=(API_SHARED_SECRET DATABASE_URL APP_URL API_URL CORS_ORIGIN)

log() { echo "[ec2-deploy] $*"; }

# --- 1. Docker ---------------------------------------------------------------
if ! command -v docker >/dev/null 2>&1; then
  log "Installing Docker..."
  if command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y docker git >/dev/null
  else
    sudo yum install -y docker git >/dev/null
  fi
  sudo systemctl enable --now docker
fi
if ! docker compose version >/dev/null 2>&1; then
  log "Installing docker compose plugin..."
  sudo dnf install -y docker-compose-plugin >/dev/null 2>&1 \
    || sudo yum install -y docker-compose-plugin >/dev/null 2>&1 \
    || {
      sudo curl -fsSL "https://github.com/docker/compose/releases/latest/download/docker-compose-$(uname -s)-$(uname -m)" \
        -o /usr/local/bin/docker-compose
      sudo chmod +x /usr/local/bin/docker-compose
      sudo ln -sf /usr/local/bin/docker-compose /usr/local/bin/docker-compose
    }
fi
sudo usermod -aG docker "$(id -un)" 2>/dev/null || true

# --- 2. Swap (t3.micro has 1GB; Rust debug builds need headroom) -------------
if [ "$(swapon --show | wc -l)" -eq 0 ]; then
  log "Creating 4G swapfile..."
  sudo fallocate -l 4G /swapfile || sudo dd if=/dev/zero of=/swapfile bs=1M count=4096
  sudo chmod 600 /swapfile
  sudo mkswap /swapfile >/dev/null
  sudo swapon /swapfile
  grep -q '/swapfile' /etc/fstab || echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab >/dev/null
fi

# --- 3. Code ----------------------------------------------------------------
if [ -d "$REPO_DIR/.git" ]; then
  log "Updating repo..."
  git -C "$REPO_DIR" fetch --quiet origin
  git -C "$REPO_DIR" reset --quiet --hard origin/main
else
  log "Cloning repo..."
  git clone --quiet "$REPO_URL" "$REPO_DIR"
fi
cd "$REPO_DIR"

if [ ! -f "$COMPOSE_FILE" ]; then
  cp docker-compose.prod.yml.example "$COMPOSE_FILE"
  log "Created $COMPOSE_FILE from example"
fi

# --- 4. Environment ---------------------------------------------------------
if [ ! -f .env ]; then
  if [ -f deploy/env.prod ]; then
    install -m 600 deploy/env.prod .env
    log "Installed deploy/env.prod as .env"
  else
    echo "ERROR: no .env and no deploy/env.prod — cannot continue" >&2
    exit 1
  fi
fi
for v in "${EXPECTED_VARS[@]}"; do
  if ! grep -q "^${v}=..*" .env; then
    echo "ERROR: $v is missing/empty in .env" >&2
    exit 1
  fi
done

# --- 5. Build & up ----------------------------------------------------------
log "Building and starting stack (this takes a while on t3.micro)..."
docker compose -f "$COMPOSE_FILE" pull postgres redis caddy 2>/dev/null || true
docker compose -f "$COMPOSE_FILE" up -d --build

# --- 6. Health check --------------------------------------------------------
log "Waiting for TLS cert + health endpoint (up to 180s)..."
ok=""
for i in $(seq 1 36); do
  if curl -fsS --max-time 10 "$HEALTH_URL" >/dev/null 2>&1; then
    ok=1
    break
  fi
  sleep 5
done

docker compose -f "$COMPOSE_FILE" ps
if [ -n "$ok" ]; then
  log "SUCCESS — backend healthy at $HEALTH_URL"
else
  log "Health check not passing yet — inspect with:"
  log "  docker compose -f $COMPOSE_FILE logs api caddy"
  exit 1
fi
