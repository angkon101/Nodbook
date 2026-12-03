param(
    [Parameter(Position = 0)]
    [ValidateSet("doctor", "install-deps", "test", "test-rust", "test-py", "lint", "build-fw", "uf2", "sim", "sim-rust", "sim-mock", "web", "audit")]
    [string]$Action = "doctor",

    [string]$Port = "auto"
)

$ErrorActionPreference = "Stop"

function Resolve-Cargo {
    $cmd = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $fallback = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
    if (Test-Path $fallback) { return $fallback }
    return $null
}

function Resolve-Rustup {
    $cmd = Get-Command rustup -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $fallback = Join-Path $env:USERPROFILE ".cargo\bin\rustup.exe"
    if (Test-Path $fallback) { return $fallback }
    return $null
}

switch ($Action) {
    "doctor" {
        Write-Host "=== Nodbook Rust Dev Environment Check ===" -ForegroundColor Cyan
        Write-Host "Python: $(python --version 2>&1)"

        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        $serialVer = python -c "import serial; print(serial.__version__)" 2>$null
        $serialOk = ($LASTEXITCODE -eq 0)
        $ErrorActionPreference = $prevPref

        if ($serialOk) {
            Write-Host "pyserial: $serialVer" -ForegroundColor Green
        } else {
            Write-Host "pyserial: NOT INSTALLED (run: .\scripts\dev.ps1 install-deps)" -ForegroundColor Yellow
        }

        $cargo = Resolve-Cargo
        $rustup = Resolve-Rustup
        if ($cargo) {
            Write-Host "Cargo: $(& $cargo --version)" -ForegroundColor Green
        } else {
            Write-Host "Cargo/Rust: NOT INSTALLED (run: winget install Rustlang.Rustup)" -ForegroundColor Yellow
        }

        if ($rustup) {
            $targets = & $rustup target list --installed
            if ($targets -contains "thumbv7em-none-eabihf") {
                Write-Host "Target thumbv7em-none-eabihf: installed" -ForegroundColor Green
            } else {
                Write-Host "Target thumbv7em-none-eabihf: MISSING (run: rustup target add thumbv7em-none-eabihf)" -ForegroundColor Yellow
            }
        }

        $elf2uf2 = Get-Command elf2uf2-rs -ErrorAction SilentlyContinue
        if ($elf2uf2) {
            Write-Host "elf2uf2-rs: $($elf2uf2.Source)" -ForegroundColor Green
        } else {
            Write-Host "elf2uf2-rs: NOT INSTALLED (optional for .uf2: cargo install elf2uf2-rs)" -ForegroundColor Yellow
        }

        $ports = [System.IO.Ports.SerialPort]::GetPortNames()
        Write-Host "Serial Ports: $(if ($ports.Count -gt 0) { $ports -join ', ' } else { 'none' })"
    }
    "install-deps" {
        python -m pip install -r requirements.txt
        $rustup = Resolve-Rustup
        if ($rustup) {
            & $rustup target add thumbv7em-none-eabihf
        } else {
            Write-Host "Install Rust first: winget install Rustlang.Rustup" -ForegroundColor Yellow
        }
    }
    "test-py" {
        python -m unittest discover -s tests -v
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    "test-rust" {
        $cargo = Resolve-Cargo
        if (-not $cargo) { throw "Cargo not found. Install Rust via: winget install Rustlang.Rustup" }
        & $cargo test --workspace
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    "test" {
        python -m unittest discover -s tests -v
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        $cargo = Resolve-Cargo
        if ($cargo) {
            & $cargo test --workspace
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        } else {
            Write-Host "Skipping Rust tests (Cargo not installed)." -ForegroundColor Yellow
        }
    }
    "lint" {
        $cargo = Resolve-Cargo
        if (-not $cargo) { throw "Cargo not found." }
        & $cargo fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        & $cargo clippy --workspace --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    "build-fw" {
        $cargo = Resolve-Cargo
        if (-not $cargo) { throw "Cargo not found." }
        & $cargo build --manifest-path firmware/Cargo.toml --release
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    "uf2" {
        $cargo = Resolve-Cargo
        if (-not $cargo) { throw "Cargo not found." }
        & $cargo build --manifest-path firmware/Cargo.toml --release
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        $elf = "firmware/target/thumbv7em-none-eabihf/release/nodbook-firmware"
        $outUf2 = "nodbook.uf2"
        $elf2uf2 = Get-Command elf2uf2-rs -ErrorAction SilentlyContinue
        if (-not $elf2uf2) { throw "elf2uf2-rs not found. Install via: cargo install elf2uf2-rs" }
        & $elf2uf2.Source $elf $outUf2
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        Write-Host "Generated $outUf2 (drag onto NICENANO / FTHR840BOOT drive)" -ForegroundColor Green
    }
    "sim" {
        python tools/sim_server.py $Port
    }
    "sim-rust" {
        python tools/sim_server.py --rust-host
    }
    "sim-mock" {
        python tools/sim_server.py --mock
    }
    "web" {
        Write-Host "Web Bluetooth Companion: http://localhost:8080" -ForegroundColor Cyan
        python -m http.server 8080 -d web
    }
    "audit" {
        $cargo = Resolve-Cargo
        if (-not $cargo) { throw "Cargo not found." }
        & $cargo audit
    }
}
