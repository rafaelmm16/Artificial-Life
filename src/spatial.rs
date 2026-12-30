/// Grade espacial toroidal de alta performance (Spatial Hash Grid)
/// para reduzir buscas de vizinhos de O(N^2) para O(1) local sem alocações por frame.
pub struct SpatialGrid {
    cell_size: f32,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<usize>>,
}

impl SpatialGrid {
    pub fn new(width: f32, height: f32, cell_size: f32) -> Self {
        let cols = ((width / cell_size).ceil() as usize).max(1);
        let rows = ((height / cell_size).ceil() as usize).max(1);
        Self {
            cell_size,
            cols,
            rows,
            cells: vec![Vec::with_capacity(8); cols * rows],
        }
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        let cols = ((width / self.cell_size).ceil() as usize).max(1);
        let rows = ((height / self.cell_size).ceil() as usize).max(1);
        if cols != self.cols || rows != self.rows {
            self.cols = cols;
            self.rows = rows;
            self.cells = vec![Vec::with_capacity(8); cols * rows];
        }
    }

    pub fn clear(&mut self) {
        for cell in &mut self.cells {
            cell.clear();
        }
    }

    #[inline]
    pub fn insert(&mut self, x: f32, y: f32, index: usize) {
        let cx = ((x / self.cell_size).floor() as isize).rem_euclid(self.cols as isize) as usize;
        let cy = ((y / self.cell_size).floor() as isize).rem_euclid(self.rows as isize) as usize;
        self.cells[cy * self.cols + cx].push(index);
    }

    /// Percorre todos os índices armazenados nas células dentro de `radius` ao redor de `(x, y)`,
    /// respeitando o espaço toroidal sem visitar a mesma célula duas vezes.
    pub fn query_radius<F: FnMut(usize)>(&self, x: f32, y: f32, radius: f32, mut f: F) {
        let cell_r = (radius / self.cell_size).ceil() as isize;
        let max_dx = cell_r.min((self.cols as isize) / 2);
        let max_dy = cell_r.min((self.rows as isize) / 2);

        let base_cx = (x / self.cell_size).floor() as isize;
        let base_cy = (y / self.cell_size).floor() as isize;

        let cols = self.cols as isize;
        let rows = self.rows as isize;

        // Se o raio cobre toda a grade em algum eixo, itera todas as colunas/linhas uma única vez
        let x_full = (cell_r * 2 + 1) >= cols;
        let y_full = (cell_r * 2 + 1) >= rows;

        let dy_start = if y_full { 0 } else { -max_dy };
        let dy_end = if y_full { rows - 1 } else { max_dy };
        let dx_start = if x_full { 0 } else { -max_dx };
        let dx_end = if x_full { cols - 1 } else { max_dx };

        for dy in dy_start..=dy_end {
            let cy = if y_full {
                dy as usize
            } else {
                (base_cy + dy).rem_euclid(rows) as usize
            };
            let row_offset = cy * self.cols;

            for dx in dx_start..=dx_end {
                let cx = if x_full {
                    dx as usize
                } else {
                    (base_cx + dx).rem_euclid(cols) as usize
                };
                for &idx in &self.cells[row_offset + cx] {
                    f(idx);
                }
            }
        }
    }
}
