# Sibling signal scan

Vectors from run 1 where any A1/A2/B1/B2 rc was negative; 20 runs per variant under T1 ./driver.

## B01_synthetic/009_stack_buffer_overflow / test09_overflow_int2.json
- zero: rc {-11: 15, -7: 5}; distinct 2
- pattern: rc {-11: 18, -7: 2}; distinct 2

## B01_synthetic/011_uninit_char_ptr / bad.json
- zero: rc {0: 20}; distinct 1
- pattern: rc {-11: 20}; distinct 1

## B01_synthetic/012_uninit_int_ptr / bad.json
- zero: rc {0: 20}; distinct 1
- pattern: rc {-11: 20}; distinct 1

## B01_synthetic/017_signed_length_confusion / test01.json
- zero: rc {-11: 20}; distinct 1
- pattern: rc {-11: 20}; distinct 1

## B01_synthetic/017_signed_length_confusion / test08.json
- zero: rc {-11: 20}; distinct 1
- pattern: rc {-11: 20}; distinct 1

## B01_synthetic/022_stdlib_div / test06.json
- zero: rc {-8: 20}; distinct 1
- pattern: rc {-8: 20}; distinct 1

## B02_synthetic/strcpy / 58.json
- zero: rc {-11: 20}; distinct 1
- pattern: rc {-11: 20}; distinct 1

## B02_synthetic/strcpy / 61.json
- zero: rc {-11: 20}; distinct 1
- pattern: rc {0: 20}; distinct 20

