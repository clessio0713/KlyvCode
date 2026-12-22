// Filtri di base con OpenCV in C++: grigi, sfocatura, bordi.
// Serve OpenCV per C++ (per esempio con vcpkg: vcpkg install opencv4).
// Compila (g++):  g++ filtri.cpp -o filtri `pkg-config --cflags --libs opencv4`
// Uso: ./filtri immagine.png   ->  scrive grigi.png, sfocata.png, bordi.png
#include <opencv2/opencv.hpp>
#include <iostream>

int main(int argc, char** argv) {
    if (argc < 2) { std::cerr << "Uso: filtri immagine\n"; return 1; }
    cv::Mat img = cv::imread(argv[1]);
    if (img.empty()) { std::cerr << "Immagine non leggibile: " << argv[1] << "\n"; return 1; }
    cv::Mat grigi, sfocata, bordi;
    cv::cvtColor(img, grigi, cv::COLOR_BGR2GRAY);
    cv::GaussianBlur(img, sfocata, cv::Size(15, 15), 0);
    cv::Canny(grigi, bordi, 80, 160);
    cv::imwrite("grigi.png", grigi);
    cv::imwrite("sfocata.png", sfocata);
    cv::imwrite("bordi.png", bordi);
    std::cout << "Immagine " << img.cols << "x" << img.rows << ": scritti grigi.png, sfocata.png, bordi.png\n";
    return 0;
}
