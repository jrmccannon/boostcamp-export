# Boostcamp Export

A Rust tool to export and sync your Boostcamp workout history into a local SQLite database.

## Features

- **Fetch Latest Data**: Automatically fetches your latest workout history from the Boostcamp API.
- **Local JSON Cache**: Saves raw API responses to `boostcamp_history.json`.
- **SQLite Storage**: Transforms and inserts data into a structured SQLite database (`boostcamp.db`).
- **Idempotent Upserts**: Safely re-run the export without creating duplicate records; it updates existing workouts and exercises while preserving local IDs.
- **Efficient Processing**: Optimized for performance with single-pass mapping and transactional database writes.

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (latest stable)
- A valid Boostcamp `AUTHORIZATION_TOKEN` (retrieved from your browser's network tab while logged into the Boostcamp web app).

## Installation

1. Clone the repository:
   ```bash
   git clone <repository-url>
   cd boostcamp-export
   ```

2. Build the project:
   ```bash
   cargo build --release
   ```

## Configuration

Create a `.env` file in the root directory (or use `.env.development`) with the following variables:

```env
URL=https://newapi.boostcamp.app/api/www/programs/history?_=1764274833556
AUTHORIZATION_TOKEN=FirebaseIdToken:your_token_here
```

*Note: The `URL` may need to be updated if the Boostcamp API endpoint changes.*

## Usage

Run the exporter:

```bash
cargo run
```

The tool will:
1. Load environment variables.
2. Attempt to fetch the latest history from Boostcamp.
3. Fall back to the local `boostcamp_history.json` if the network request fails.
4. Update the local SQLite database (`boostcamp.db`).

## Database Schema

The SQLite database (`boostcamp.db`) contains three main tables:

- **workouts**: High-level workout metadata (date, title, program day).
- **exercises**: Exercise details, including muscle groups (stored as JSON) and the relationship to workouts.
- **sets**: Individual set data (weight, reps, RPE).

## License

This project is licensed under the MIT License.
